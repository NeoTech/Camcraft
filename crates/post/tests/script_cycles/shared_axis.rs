//! #9295 (second pre-review of #9508): several holes of one section on one axis, some posted as
//! canned cycles and some as the plain moves of their chain. A post that has written a canned
//! cycle writes no move of that hole's column at or below R, so a chain hole right after it on
//! the same axis was lost with no message when the retract plane is at R (12 posts), and the two
//! HEIDENHAIN posts refused the section at every plane. `camcraft_cl::cl::plain_holes` now posts
//! such a canned hole as plain moves too.
//!
//! The rule that is pinned: for every shipped mill post, each hole of the section is in the
//! program with its own bottom at its own XY ([`super::hole_reader`]).
//!
//! Provenance: our own audit over the shipped posts. No vendor material.
//!
//! Gate map: covers camcraft_post::post::deep_chain, camcraft_cl::cl (plain_hole),
//! camcraft_post::post::engine, assets/posts/*.cps.

use super::deep_peck_chain::{mill, posts, read, LATHE_POSTS, NO_MILL_DRILLING};
use super::hole_reader::{each_hole_is_cut, Hole};
use camcraft_post::cl::{ChipBreak, Cycle, CycleKind, DeepPeck, MoveKind, PathBuilder, Toolpath};
use camcraft_post::geo2d::Point2;
use camcraft_post::geometry::Point3;
use camcraft_post::post::{cnc, dump, engine, Dump};
use Kind::{Deep, Drill, Group, Stated};

const R: f64 = 1.0;
const PECK: f64 = 2.0;
const RETRACT: f64 = 0.2;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    /// A canned one-plunge hole.
    Drill,
    /// A canned full-retract peck.
    Deep,
    /// A Peck hole with a stated chip-break retract (#9295): plain moves.
    Stated,
    /// A hole of the deep-hole pecking group (#4095): plain moves.
    Group,
}

/// One hole: its kind, its axis, its bottom.
type At = (Kind, f64, f64, f64);

/// The moves of a hole after the rapid to R, as motion makes them.
fn chain(kind: Kind, bottom: f64) -> Vec<(MoveKind, f64)> {
    if kind == Drill {
        return vec![(MoveKind::Plunge, bottom), (MoveKind::Rapid, R)];
    }
    let mut zs = Vec::new();
    let mut t = R - PECK;
    while t > bottom + 1e-9 {
        zs.push((MoveKind::Plunge, t));
        match kind {
            Stated => zs.push((MoveKind::Rapid, (t + RETRACT).min(R))),
            Group => zs.extend([(MoveKind::Rapid, R), (MoveKind::Rapid, t + 1.0)]),
            _ => zs.push((MoveKind::Rapid, R)),
        }
        t -= PECK;
    }
    zs.extend([(MoveKind::Plunge, bottom), (MoveKind::Rapid, R)]);
    zs
}

/// The section of `holes` in that order, with the traverse at `plane` and `dwell` on its canned holes.
fn path(holes: &[At], plane: f64, dwell: f64) -> Toolpath {
    let mut b = PathBuilder::new(Point3::new(holes[0].1, holes[0].2, plane.max(5.0)));
    for &(kind, x, y, bottom) in holes {
        let at = |z: f64| Point3::new(x, y, z);
        b.push(MoveKind::Rapid, at(plane), None);
        b.push(MoveKind::Rapid, at(R), None);
        let first_move = b.moves_len();
        for (k, z) in chain(kind, bottom) {
            b.push(k, at(z), (k != MoveKind::Rapid).then_some(100.0));
        }
        let group = DeepPeck { decrement: 0.0, min_peck: 0.0, chip_break_depth: 0.0, chip_break_retract: 0.0, advance_stop: 1.0, start_depth: 0.0, preposition_feed: None };
        b.push_cycle(Cycle {
            kind: match kind {
                Drill => CycleKind::Drill,
                Stated => CycleKind::Peck,
                Deep | Group => CycleKind::Deep,
            },
            xy: Point2::new(x, y),
            r_z: R,
            bottom_z: bottom,
            entry_z: 0.0,
            peck: if kind == Drill { 0.0 } else { PECK },
            dwell: if matches!(kind, Drill | Deep) { dwell } else { 0.0 },
            first_move,
            deep: (kind == Group).then_some(group),
            chip_break: ChipBreak { retract: (kind == Stated).then_some(RETRACT) },
        });
        b.push(MoveKind::Rapid, at(plane), None);
    }
    b.push(MoveKind::Rapid, Point3::new(holes[holes.len() - 1].1, holes[holes.len() - 1].2, plane.max(5.0)), None);
    b.finish()
}

fn section(path: &Toolpath, plane: f64, name: &str) -> Vec<cnc::Record> {
    let d = Dump {
        op_name: name,
        tool_number: 4,
        tool_name: "DRILL 6",
        tool_kind: "drill",
        tool_diameter: 6.0,
        rpm: 2400.0,
        clearance_z: 5.0,
        retract_z: plane,
        top_z: 0.0,
        stock: [-50.0, 50.0, -50.0, 50.0],
        stock_top_z: 0.0,
        stock_bottom_z: Some(-30.0),
        ..Dump::default()
    };
    dump(path, &d)
}

fn mill_posts() -> Vec<String> {
    let v: Vec<String> = posts().into_iter().filter(|s| !NO_MILL_DRILLING.contains(&s.as_str()) && !LATHE_POSTS.contains(&s.as_str())).collect();
    assert_eq!(v.len(), 19, "the shipped mill posts: {v:?}");
    v
}

fn run(stem: &str, text: &str) -> engine::PostOutput {
    engine::run(&read(&format!("assets/posts/{stem}.cps")), &mill(stem), text).unwrap_or_else(|e| panic!("{stem}: refused: {e}\n{text}"))
}

/// The holes as the path cuts them.
fn wanted(holes: &[At]) -> Vec<Hole> {
    holes.iter().map(|&(kind, x, y, bottom)| Hole { xy: [x, y], r: R, zs: chain(kind, bottom).iter().filter(|(k, _)| *k != MoveKind::Rapid).map(|(_, z)| *z).collect() }).collect()
}

/// Post `holes` with every mill post, the retract plane at R and above it: no refusal, no
/// warning, and each hole is in the program. Returns the cycle records of the stream.
fn every_post_cuts_each_hole(holes: &[At]) -> usize {
    let mut records = 0;
    for plane in [R, R + 4.0] {
        let text = cnc::serialize(&section(&path(holes, plane, 0.0), plane, "Axis"));
        records = text.matches("\nCYCLE ").count();
        for stem in mill_posts() {
            let out = run(&stem, &text);
            assert!(out.warnings.is_empty(), "{stem}, plane {plane}, {holes:?}: {:?}\n{}", out.warnings, out.program);
            each_hole_is_cut(&out.program, &wanted(holes)).unwrap_or_else(|e| panic!("{stem}, plane {plane}, {holes:?}: {e}\n{}", out.program));
        }
    }
    records
}

/// Two and three holes on one axis, in every order that matters, with both kinds of chain hole.
/// `records` is how many of them keep a canned cycle: those after the last chain hole of the
/// axis, and no other.
#[test]
fn every_mill_post_cuts_each_hole_of_one_axis_in_every_order() {
    for hole in [Stated, Group] {
        let lists: [(&[(Kind, f64)], usize); 9] = [
            (&[(Drill, -3.0), (hole, -12.0)], 0),
            (&[(hole, -12.0), (Drill, -3.0)], 1),
            // The shallow bottom is a depth of the deeper chain too.
            (&[(Drill, -5.0), (hole, -12.0)], 0),
            (&[(Drill, -3.0), (Drill, -5.5), (hole, -12.0)], 0),
            (&[(Drill, -3.0), (hole, -12.0), (Drill, -5.5)], 1),
            (&[(hole, -12.0), (Drill, -3.0), (hole, -9.5)], 0),
            (&[(Deep, -15.0), (hole, -8.0)], 0),
            (&[(Drill, -3.0), (Deep, -15.0), (hole, -8.0)], 0),
            (&[(hole, -8.0), (Deep, -15.0), (Drill, -3.0)], 2),
        ];
        for (list, records) in lists {
            let holes: Vec<At> = list.iter().map(|&(k, z)| (k, 10.0, -7.0, z)).collect();
            assert_eq!(every_post_cuts_each_hole(&holes), records, "the canned cycles of {holes:?}");
        }
    }
}

/// Holes beside each other, along X and along Y, keep their canned cycles: a chain hole of
/// another column takes none away, and none is lost.
#[test]
fn every_mill_post_cuts_each_hole_beside_another_column_along_x_and_along_y() {
    for (x, y) in [(20.0, 0.0), (0.0, 20.0), (0.003, 0.0), (0.0, 0.003)] {
        assert_eq!(every_post_cuts_each_hole(&[(Drill, 0.0, 0.0, -3.0), (Stated, x, y, -12.0)]), 1);
        assert_eq!(every_post_cuts_each_hole(&[(Stated, 0.0, 0.0, -12.0), (Drill, x, y, -3.0)]), 1);
        // The hole between them starts another column, so the first one keeps its cycle.
        assert_eq!(every_post_cuts_each_hole(&[(Drill, 0.0, 0.0, -3.0), (Stated, x, y, -12.0), (Stated, 0.0, 0.0, -9.5)]), 1);
        // Two two-eye brackets.
        assert_eq!(every_post_cuts_each_hole(&[(Drill, 0.0, 0.0, -3.0), (Stated, 0.0, 0.0, -12.0), (Drill, x, y, -3.0), (Stated, x, y, -12.0)]), 0);
    }
}

/// Two eyes whose fitted centres differ by less than the stream can say are one column: the
/// stream rounds both to one XY.
#[test]
fn two_holes_under_one_step_of_the_stream_apart_are_one_axis() {
    for (x, y) in [(0.0004, 0.0), (0.0, -0.0004), (0.0003, 0.0003)] {
        assert_eq!(every_post_cuts_each_hole(&[(Drill, 0.0, 0.0, -3.0), (Stated, x, y, -12.0)]), 0);
    }
}

/// The section's end closes a canned cycle: a chain hole of the next operation on the same axis
/// is cut, and the canned hole of the operation before it keeps its cycle and its dwell.
#[test]
fn a_chain_hole_of_the_next_operation_on_the_axis_is_cut() {
    for plane in [R, R + 4.0] {
        let (one, two) = ([(Drill, 0.0, 0.0, -3.0)], [(Stated, 0.0, 0.0, -12.0)]);
        let mut records = section(&path(&one, plane, 0.0), plane, "One");
        records.extend(section(&path(&two, plane, 0.0), plane, "Two"));
        let text = cnc::serialize(&records);
        assert_eq!(text.matches("\nCYCLE ").count(), 1);
        for stem in mill_posts() {
            let out = run(&stem, &text);
            assert!(out.warnings.is_empty(), "{stem}: {:?}", out.warnings);
            each_hole_is_cut(&out.program, &wanted(&[one[0], two[0]])).unwrap_or_else(|e| panic!("{stem}, plane {plane}: {e}\n{}", out.program));
        }
    }
}

/// What plain moves cannot do is never dropped: the canned hole that would lose its dwell is a
/// counted warning that names it (the program is refused). After the chain hole it keeps its
/// cycle, so it keeps its dwell and nothing is refused.
#[test]
fn a_dwell_that_plain_moves_would_lose_is_refused_by_name_and_kept_where_nothing_is_lost() {
    for kind in [Drill, Deep] {
        let text = cnc::serialize(&section(&path(&[(kind, 10.0, -7.0, -9.0), (Stated, 10.0, -7.0, -12.0)], R, 0.5), R, "Dwell"));
        for stem in mill_posts() {
            let warnings = engine::run(&read(&format!("assets/posts/{stem}.cps")), &mill(&stem), &text).map(|o| o.warnings).unwrap_or_else(|e| vec![e.to_string()]);
            assert!(warnings.iter().any(|w| w.contains("the hole at X10.000 Y-7.000 to Z-9.000 stands on the axis of the hole after it") && w.contains("lose its dwell at the bottom") && w.contains("drill that hole in an operation of its own, set the dwell to 0, or clear")), "{stem}, {kind:?}: {warnings:?}");
        }
    }
    let kept = cnc::serialize(&section(&path(&[(Stated, 10.0, -7.0, -12.0), (Drill, 10.0, -7.0, -3.0)], R, 0.5), R, "Dwell"));
    let out = run("fanuc", &kept);
    assert!(out.warnings.is_empty() && out.program.contains("G82 X10. Y-7. Z-3. R1. P500"), "{:?}\n{}", out.warnings, out.program);
}

/// A stream that puts a cycle with an action of its own before a chain hole (no document
/// does: one tool drills or taps) is refused by name, not written without that action.
#[test]
fn a_tap_before_a_chain_hole_of_its_axis_is_refused_by_name() {
    let mut t = path(&[(Drill, 0.0, 0.0, -3.0), (Stated, 0.0, 0.0, -12.0)], R, 0.0);
    t.cycles[0].kind = CycleKind::Tap;
    let out = run("fanuc", &cnc::serialize(&section(&t, R, "Tap")));
    assert!(out.warnings.iter().any(|w| w.contains("stands on the axis of the hole after it") && w.contains("what its cycle does beyond its moves")), "{:?}", out.warnings);
}
