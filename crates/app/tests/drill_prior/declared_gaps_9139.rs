//! #9139: a round, a stepped model or a turned box does not fill its bounds.
//! A setup that takes it and declares a full block of the same height has
//! material in the empty part. A disc there feeds with its holder in that
//! material: verify must name it and the post must refuse it. The cuts of the
//! earlier setup stay air where the carried stock was.
//!
//! #9140: a block that a setup in the middle of the carry declares is not
//! carried on, so the post is held by name.
//!
//! Provenance: the jobs of the two issues, our own synthetic fixtures; no
//! vendor material.
//!
//! Gate map (#9139, #9140): covers app::rest (declared_past, declared_over,
//! staged), app::operation (carried_stock, stamp_9073),
//! app::setup_stock_between, app::posting (the gate).
//! Lane shape: all tests here run in seconds.

use camcraft_app::commands::{AddTool, AlignPartToSetup, CreateOperation, CreateSetup, SetSetupStockSource};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{Mesh, Point3};
use camcraft_app::operation::{DECLARED_GAPS_NOTED, OpStatus, SrcRef, carried_problems, status_of};
use camcraft_app::rest::{self, DeclaredReach, declared_reach};
use camcraft_app::schema::Location;
use camcraft_app::setup_stock::StockSource;
use camcraft_app::stock::StockShape;
use camcraft_app::verify::Warning;
use camcraft_app::{model, posting};

use super::declared_over_9073::{Doc, block, channel, disc, disc_at, posts, probe, refused, sources};

const ROUND: StockShape = StockShape::Cylinder { diameter: 100.0, height: 30.0 };

fn full(dx: f64, dy: f64, dz: f64) -> StockShape {
    StockShape::Box { dx, dy, dz }
}

/// 100 x 40, 30 mm high at X < 0 and 10 mm high at X > 0.
pub(super) fn stepped() -> Mesh {
    let outline = [(-50.0, 0.0), (0.0, 0.0), (50.0, 0.0), (50.0, 10.0), (0.0, 10.0), (0.0, 30.0), (-50.0, 30.0)];
    extruded(&outline, &[[0, 1, 4], [0, 4, 5], [0, 5, 6], [1, 2, 3], [1, 3, 4]])
}

/// The outline (X, Z), counterclockwise and cut into `caps`, from Y-20 to Y20.
pub(super) fn extruded(outline: &[(f64, f64)], caps: &[[usize; 3]]) -> Mesh {
    let p = |i: usize, y: f64| Point3::new(outline[i].0, y, outline[i].1);
    let mut f = Vec::new();
    for i in 0..outline.len() {
        let n = (i + 1) % outline.len();
        super::quad(p(i, -20.0), p(i, 20.0), p(n, 20.0), p(n, -20.0), &mut f);
    }
    for &[a, b, c] in caps {
        f.push(super::Triangle::new(p(a, -20.0), p(b, -20.0), p(c, -20.0)));
        f.push(super::Triangle::new(p(a, 20.0), p(c, 20.0), p(b, 20.0)));
    }
    Mesh::from_facets(f)
}

fn round() -> Doc {
    Doc::carrying(None, ROUND, Location::default())
}

fn from_step() -> Doc {
    Doc::carrying(Some(stepped()), StockShape::FromModel { source: "blank".into() }, Location::default())
}

/// A box of 100 x 40 x 30 that Setup2 sees turned 45 degrees about Z.
fn turned() -> Doc {
    let mut d = Doc::new(30.0, None);
    let w = &d.world;
    d.history.execute(w, AlignPartToSetup::angles(w, "Setup2", [0.0, 0.0, 45.0]).expect("turn"));
    d
}

/// A bar of 30 mm that lies along X, from Z0 to Z30.
fn laid() -> Doc {
    let s = std::f64::consts::FRAC_1_SQRT_2;
    let at = Location { pos: Point3::new(-50.0, 0.0, 15.0), rot: [0.0, s, 0.0, s] };
    Doc::carrying(None, StockShape::Cylinder { diameter: 30.0, height: 100.0 }, at)
}

fn holder_hits(d: &Doc) -> bool {
    d.verdict().1.iter().any(|w| matches!(w, Warning::ShankHit { .. }))
}

pub(super) fn reach(d: &Doc, setup: &str) -> Option<DeclaredReach> {
    declared_reach(&d.world, "Disc", Some(setup))
}

type Job = (&'static str, fn() -> Doc, StockShape, (f64, f64));

/// Each job has the disc beside the declared block and far from the carried
/// stock.
fn jobs() -> [Job; 4] {
    [
        ("a round", round, full(100.0, 100.0, 30.0), (44.0, 58.0)),
        ("a stepped model", from_step, full(100.0, 40.0, 30.0), (25.0, 28.0)),
        ("a turned box", turned, full(90.0, 90.0, 30.0), (38.0, 53.0)),
        // A hair under the top of the bar: its facets do not reach Z30.
        ("a lying bar", laid, full(100.0, 40.0, 29.0), (0.0, 28.0)),
    ]
}

/// The jobs of the issue: the holder feeds through the declared material. A
/// path that was made before the block was declared reads Stale one time.
#[test]
fn a_block_over_an_empty_part_of_the_carried_stock_holds_the_post() {
    for (what, doc, declared, (x, y)) in jobs() {
        for src in sources() {
            let mut d = doc();
            d.add("Disc", "Short", src.clone(), disc_at(x, y));
            assert_eq!(reach(&d, "Setup2"), None, "{what}: nothing is declared");
            d.declare(declared.clone());
            assert!(!d.fresh("Disc"), "{what}, {src:?}: the declared block is judged: stale");
            d.generate("Disc");
            assert!(d.fresh("Disc"), "{what}, {src:?}: stale one time only");
            assert_eq!(reach(&d, "Setup2"), Some(DeclaredReach::Gaps), "{what}");
            refused(&format!("{what}, {src:?}"), &d);
        }
    }
}

/// A lying bar under a taller block is the case of #9073. The section of the
/// bar is pinned in `stock_sim::declared_gaps`: the holder law does not read it.
#[test]
fn a_taller_block_over_a_lying_bar_holds_the_post() {
    let mut d = laid();
    d.declare(full(100.0, 40.0, 40.0));
    d.add("Disc", "Short", SrcRef::Stock, disc(28.0));
    assert_eq!(reach(&d, "Setup2"), Some(DeclaredReach::Over));
    refused("40 mm over a bar of 30 mm", &d);
}

#[test]
fn a_disc_clear_of_the_declared_block_posts() {
    for (what, doc, declared, (x, y)) in jobs() {
        for src in sources() {
            let mut d = doc();
            d.declare(declared.clone());
            d.add("Disc", "Short", src.clone(), disc_at(x, y + 30.0));
            posts(&format!("{what}, {src:?}"), &d);
        }
    }
    // The holder just clear of the block.
    for src in sources() {
        let mut d = round();
        d.declare(full(100.0, 100.0, 30.0));
        d.add("Disc", "Short", src.clone(), disc_at(44.0, 65.0));
        assert!(!holder_hits(&d), "{src:?}: {:?}", d.verdict().1);
    }
}

/// A pocket that Setup1 cut in the round is air for Setup2, in the two grids
/// of the program ahead; the corner that only Setup2 declares is material, and
/// the cut of Setup2 itself goes through it.
#[test]
fn a_cut_of_the_earlier_setup_stays_air_where_the_carried_stock_was() {
    let mut d = round();
    d.activate("Setup1");
    d.add("Before", "Mill", SrcRef::Stock, channel());
    d.activate("Setup2");
    d.declare(full(100.0, 100.0, 30.0));
    d.add("Own", "Mill", SrcRef::Stock, {
        let mut own = channel();
        if let camcraft_app::operation::OpParams::Slot { a, b, width, .. } = &mut own {
            (*a, *b, *width) = (Point2::new(-46.0, -46.0), Point2::new(-46.0, -30.0), 8.0);
        }
        own
    });
    d.add("Disc", "Short", SrcRef::Stock, disc_at(44.0, 58.0));
    let left = rest::prior_plan(&d.world, "Disc", Some("Setup2"), 3.0).expect("readable").expect("a plan").simulate().expect("left");
    let mask = rest::stage_prior(&d.world, "Disc", Some("Setup2"), 3.0).expect("staged").simulate().expect("cut").grid.expect("a mask");
    for (what, grid) in [("left", &left), ("mask", &mask)] {
        let top = |x: f64, y: f64| grid.top_at(grid.col(Point2::new(x, y)).expect("on the grid"));
        assert_eq!(top(0.0, 15.0), 10.0, "{what}: Setup1 cut it");
        assert_eq!(top(-35.0, 0.0), 30.0, "{what}: carried and uncut");
        assert_eq!(top(46.0, 46.0), 30.0, "{what}: declared and uncut");
        assert_eq!(top(-46.0, -46.0), 10.0, "{what}: Setup2 cut it");
    }
    refused("the corner that is not cut", &d);
}

/// The same shape declared again has no gap: its grid is the grid with no
/// declared stock. A box that is square to the two setups is not read at all:
/// its stamp has no salt.
#[test]
fn a_declared_stock_equal_to_the_carried_one_changes_nothing() {
    let same = StockShape::FromModel { source: "blank".into() };
    for (what, doc, declared, (x, y)) in [
        ("a round", round as fn() -> Doc, ROUND, (44.0, 44.0)),
        ("a stepped model", from_step, same, (25.0, 0.0)),
    ] {
        let mut read = Vec::new();
        for own in [None, Some(declared)] {
            let mut d = doc();
            if let Some(shape) = own {
                d.declare(shape);
            }
            d.add("Channel", "Mill", SrcRef::Stock, channel());
            d.add("Disc", "Short", SrcRef::Stock, disc_at(x, y + 30.0));
            assert_eq!(notes(&d), Vec::<String>::new(), "{what}");
            let left = rest::prior_plan(&d.world, "Disc", Some("Setup2"), 3.0).expect("readable").expect("a plan").simulate().expect("left");
            let in_the_empty_part = left.col(Point2::new(x, y)).map(|c| left.top_at(c));
            assert!(in_the_empty_part.is_none_or(|top| top < 29.0), "{what}: {in_the_empty_part:?}");
            read.push((left.stock_z, left.tops().collect::<Vec<_>>()));
        }
        assert!(read[0] == read[1], "{what}: the two grids are equal");
    }
    let mut d = Doc::new(30.0, Some(block(100.0, 30.0)));
    d.add("Disc", "Short", SrcRef::Stock, disc(28.0));
    assert_eq!(reach(&d, "Setup2"), None, "a square box fills its bounds");
    assert_eq!(notes(&d), Vec::<String>::new());
}

pub(super) fn notes(d: &Doc) -> Vec<String> {
    let tp = model::toolpath_of(&d.world, &model::find_by_name(&d.world, "Disc").expect("op")).expect("path");
    tp.path.notes.iter().filter(|n| n.starts_with(DECLARED_GAPS_NOTED)).cloned().collect()
}

#[test]
fn the_path_names_the_two_setups_of_the_gap() {
    let mut d = round();
    d.declare(full(100.0, 100.0, 30.0));
    d.add("Disc", "Short", SrcRef::Stock, disc_at(44.0, 58.0));
    let said = notes(&d);
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said[0].contains("'Setup1'") && said[0].contains("'Setup2'"), "{}", said[0]);
}

/// An edit of the declared block after the path was made is read.
#[test]
fn an_edit_of_the_declared_block_reads_stale() {
    for src in sources() {
        let mut d = round();
        // The two blocks are inside the bounds of the round.
        d.declare(full(100.0, 60.0, 30.0));
        d.add("Disc", "Short", src.clone(), disc_at(44.0, 58.0));
        assert!(!holder_hits(&d), "{src:?}: 60 wide: {:?}", d.verdict().1);
        d.declare(full(100.0, 100.0, 30.0));
        assert!(!d.fresh("Disc"), "{src:?}: a wider block: stale");
        d.generate("Disc");
        refused(&format!("{src:?}: 100 wide"), &d);
    }
}

/// The same round, or a smaller one on its axis, has no gap at each turn about
/// Z. The facets of the two agree only at a step of 11.25 degrees, so 30 and 60
/// degrees left slivers at the rim. A round that stands past it is read.
#[test]
fn an_equal_round_has_no_gap_after_a_turn_about_z() {
    let wide = |diameter: f64| StockShape::Cylinder { diameter, height: 30.0 };
    for turn in [30.0, 45.0, 60.0, 90.0] {
        let doc = || {
            let mut d = round();
            let w = &d.world;
            d.history.execute(w, AlignPartToSetup::angles(w, "Setup2", [0.0, 0.0, turn]).expect("turn"));
            d
        };
        for same in [ROUND, wide(90.0)] {
            let mut d = doc();
            d.declare(same.clone());
            d.add("Disc", "Short", SrcRef::Stock, disc_at(0.0, 90.0));
            assert_eq!(reach(&d, "Setup2"), None, "{turn} degrees, {same:?}");
            assert_eq!(notes(&d), Vec::<String>::new(), "{turn} degrees, {same:?}");
        }
        let mut d = doc();
        d.declare(wide(104.0));
        d.add("Disc", "Short", SrcRef::Stock, disc_at(0.0, 90.0));
        assert_eq!(reach(&d, "Setup2"), Some(DeclaredReach::Gaps), "{turn} degrees: 2 mm past the carried round");
    }
}

/// A smaller round beside the axis is not a bar in the bar: it is inside the
/// bounds of the carried round and stands 5.5 mm past it on the diagonal. The
/// holder is 0.6 mm clear of the carried round, so only the gap can name it.
#[test]
fn a_smaller_round_beside_the_axis_is_read() {
    for src in sources() {
        let mut d = round();
        d.declare_at(StockShape::Cylinder { diameter: 60.0, height: 30.0 }, Point3::new(18.0, 18.0, 0.0));
        d.add("Disc", "Short", src.clone(), disc_at(45.0, 45.0));
        assert_eq!(reach(&d, "Setup2"), Some(DeclaredReach::Gaps), "{src:?}");
        refused(&format!("{src:?}"), &d);
    }
}

/// A probe ahead cuts nothing and must not refuse the read of the gap.
#[test]
fn a_probe_ahead_does_not_refuse_the_gap() {
    let mut d = round();
    d.declare(full(100.0, 100.0, 30.0));
    let w = &d.world;
    d.history.execute(w, AddTool::new(w, "PROBE-4", camcraft_app::tools::probe_tool(4.0, 30.0)).expect("probe"));
    d.history.execute(w, CreateOperation::new(w, "Probe", "PROBE-4", SrcRef::Stock, probe()).expect("probe op"));
    d.add("Disc", "Short", SrcRef::Stock, disc_at(44.0, 58.0));
    // The probe has no path here, and that alone holds the post.
    let (feed, warns, _) = d.verdict();
    assert!(feed && d.fresh("Disc"), "{warns:?}");
    assert_eq!(notes(&d).len(), 1);
}

/// A new setup, active, after `before`, that takes the stock of `before`.
pub(super) fn takes(d: &mut Doc, name: &str, before: &str) {
    let w = &d.world;
    d.history.execute(w, CreateSetup::new(w, Some(name), Some(before)).expect("setup"));
    d.history.execute(w, SetSetupStockSource::new(w, name, StockSource::FromPrevious).expect("carry"));
    d.activate(name);
}

/// The post of the active setup is held for the block of `mid`.
pub(super) fn held(what: &str, d: &Doc, mid: &str) {
    let lines = carried_problems(&d.world);
    assert!(lines.iter().any(|l| l.contains(&format!("setup '{mid}' declares a stock that"))), "{what}: {lines:?}");
    let refusal = posting::post_setup_unwritten(&d.world).map(|_| ()).map_err(|e| format!("{e:?}")).expect_err(what);
    assert!(refusal.contains("that material is not carried into"), "{what}: {refusal}");
}

fn not_held(what: &str, d: &Doc) {
    assert_eq!(carried_problems(&d.world), Vec::<String>::new(), "{what}");
}

/// The job of #9140: 10 mm, then 30 mm declared, then a setup that takes it.
/// The setups with operations do not change the answer.
#[test]
fn a_block_that_a_middle_setup_declares_holds_the_post_of_the_next_one() {
    for (op1, op2) in [(false, false), (true, false), (false, true)] {
        for late in [false, true] {
            let what = format!("op in Setup1 {op1}, in Setup2 {op2}, declared late {late}");
            let mut d = Doc::new(10.0, (!late).then(|| block(100.0, 30.0)));
            for (setup, wanted) in [("Setup1", op1), ("Setup2", op2)] {
                if wanted {
                    d.activate(setup);
                    d.add(&format!("In{setup}"), "Short", SrcRef::Stock, disc(34.0));
                }
            }
            d.activate("Setup2");
            takes(&mut d, "Setup3", "Setup2");
            d.add("Disc", "Short", SrcRef::Stock, disc(28.0));
            if late {
                not_held(&what, &d);
                d.activate("Setup2");
                d.declare(block(100.0, 30.0));
                if op2 {
                    // #9073: its own path reads Stale, and that holds the post first.
                    assert!(!d.fresh("InSetup2"), "{what}");
                    d.generate("InSetup2");
                }
                d.activate("Setup3");
                if op2 {
                    d.generate("Disc");
                }
                assert!(d.fresh("Disc"), "{what}: the document is read, not the stamp");
            }
            held(&what, &d, "Setup2");
        }
    }
}

/// With an equal block, a lower one and none in the middle, nothing is lost.
#[test]
fn a_middle_block_inside_the_carried_stock_holds_nothing() {
    for declared in [None, Some(10.0), Some(8.0)] {
        let mut d = Doc::new(10.0, declared.map(|dz| block(100.0, dz)));
        takes(&mut d, "Setup3", "Setup2");
        d.add("Disc", "Short", SrcRef::Stock, disc(28.0));
        not_held(&format!("declared {declared:?}"), &d);
        posts(&format!("declared {declared:?}"), &d);
    }
}

/// The larger block is found from a turned setup and through more setups.
#[test]
fn a_middle_block_is_found_through_a_turn_and_through_more_setups() {
    let mut d = Doc::new(10.0, Some(block(100.0, 30.0)));
    takes(&mut d, "Setup3", "Setup2");
    let w = &d.world;
    d.history.execute(w, AlignPartToSetup::angles(w, "Setup3", [180.0, 0.0, 0.0]).expect("flip"));
    d.add("Disc", "Short", SrcRef::Stock, disc(34.0));
    held("a flip", &d, "Setup2");

    let mut d = Doc::new(10.0, Some(block(100.0, 30.0)));
    takes(&mut d, "Setup3", "Setup2");
    takes(&mut d, "Setup4", "Setup3");
    d.add("Disc", "Short", SrcRef::Stock, disc(34.0));
    held("two setups with no operation", &d, "Setup2");
}

/// The middle block fills the empty part of a round and of a model.
#[test]
fn a_middle_block_over_an_empty_part_holds_the_post() {
    for (what, doc, declared, (x, y)) in [jobs()[0].clone(), jobs()[1].clone()] {
        let mut d = doc();
        takes(&mut d, "Setup3", "Setup2");
        d.add("Disc", "Short", SrcRef::Stock, disc_at(x, y));
        not_held(what, &d);
        d.activate("Setup2");
        d.declare(declared);
        d.activate("Setup3");
        held(what, &d, "Setup2");
    }
}

/// A setup that declares the whole middle block itself is judged against that
/// block: the post is not held for the middle setup, and a holder in the
/// declared material is still refused. A lower block does not hold it all.
#[test]
fn a_setup_that_declares_the_middle_block_itself_is_judged_on_it() {
    let doc = |dz: f64, y: f64| {
        let mut d = Doc::new(10.0, Some(block(100.0, 30.0)));
        takes(&mut d, "Setup3", "Setup2");
        d.declare(block(100.0, dz));
        d.add("Disc", "Short", SrcRef::Stock, disc(y));
        d
    };
    for dz in [30.0, 40.0] {
        let what = format!("Setup3 declares {dz} mm");
        let d = doc(dz, 34.0);
        not_held(&what, &d);
        posts(&what, &d);
        let d = doc(dz, 28.0);
        not_held(&what, &d);
        refused(&what, &d);
    }
    held("Setup3 declares 20 mm", &doc(20.0, 34.0), "Setup2");

    // A block that is wider and not taller: the holder over its edge at Y30.
    let wide = |y: f64| {
        let mut d = Doc::new(30.0, Some(full(100.0, 60.0, 30.0)));
        takes(&mut d, "Setup3", "Setup2");
        d.declare(full(100.0, 60.0, 30.0));
        d.add("Disc", "Short", SrcRef::Stock, disc(y));
        d
    };
    let d = wide(38.0);
    not_held("a wider block", &d);
    refused("a wider block", &d);
    let d = wide(44.0);
    not_held("clear of a wider block", &d);
    assert!(!holder_hits(&d), "clear of a wider block: {:?}", d.verdict().1);
}

/// A middle block that goes under the bottom of the carried stock is held, also
/// when the later setup declares it: no rule there reads material under the
/// carried bottom, and a column that was cut through reads as air.
#[test]
fn a_middle_block_under_the_carried_bottom_is_held_when_it_is_declared_again() {
    for (under, holds) in [(0.0, false), (10.0, true)] {
        let what = format!("{under} mm under the carried bottom");
        let own = |d: &mut Doc| d.declare_at(full(100.0, 60.0, 30.0 + under), Point3::new(0.0, 0.0, -under));
        let mut d = Doc::new(30.0, None);
        own(&mut d);
        takes(&mut d, "Setup3", "Setup2");
        own(&mut d);
        d.add("Disc", "Short", SrcRef::Stock, disc(44.0));
        if holds {
            held(&what, &d, "Setup2");
        } else {
            not_held(&what, &d);
        }
    }
}

/// A setup that has its own stock takes nothing through the middle one.
#[test]
fn a_setup_with_its_own_stock_is_not_held() {
    let mut d = Doc::new(10.0, Some(block(100.0, 30.0)));
    takes(&mut d, "Setup3", "Setup2");
    let w = &d.world;
    d.history.execute(w, SetSetupStockSource::new(w, "Setup3", StockSource::Own).expect("own"));
    d.declare(block(100.0, 30.0));
    d.add("Disc", "Short", SrcRef::Stock, disc(34.0));
    not_held("an own stock", &d);
    let op = model::find_by_name(&d.world, "Disc").expect("op");
    assert_eq!(status_of(&d.world, &op), OpStatus::Ok);
}
