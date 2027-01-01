//! #9675: the ways out that the text of a Plasma Profile names, in each drawing of
//! `common/dxf_layouts.rs`, with an engraving line and with closed frames. The pin reads the ways out in
//! the text and follows each one up to the post. The torch keeps clear of the contours that are picked
//! with its own only: beside a window with a gap, which cannot be picked with a side, its lead goes into
//! the window. So a side for each chain is no way out that a text names.
//! Gate map: covers app::operation (dxf_way_out, dxf_outline, dxf_open_outline, contour_sketch_pick, plasma_sketch, plasma_op, stamp_10293), motion::plasma.
//! Provenance: our own tests over our own made-up drawings.

use super::dxf_sketch::layouts::{faults, layouts, Layout, PART};
use super::dxf_sketch::open_contours::{drawing, lines, sides, FRAME};
use super::dxf_sketch::{setup_sketch_plasma_world, stock_plasma_op, TORCH};

use camcraft_app::commands::{CreateOperation, GenerateOperation};
use camcraft_app::model;
use camcraft_app::operation::{self, ChainOverride, ChainSide, FeatureSel, GeoSel, OpParams, OpStatus, SrcRef};
use camcraft_app::posting;
use camcraft_app::sketch;

/// What is wrong with a cut of the closed contours of `l` that `dxf` holds, all picked in one operation:
/// its cuts, its status and its post. `Err` when the operation refuses. The clearance of a contour that
/// is not cut is half of the kerf of 1.5 mm.
fn job(tag: &str, dxf: &str, l: &Layout, each: bool) -> Result<Vec<String>, String> {
    let (dir, world, mut h) = setup_sketch_plasma_world(&format!("9675-way-{tag}"), dxf);
    let _ = std::fs::remove_dir_all(&dir);
    let mut op = stock_plasma_op();
    let (_, sketch) = sketch::find(&world, "plate").expect("plate");
    let part: Vec<_> = sketch.data.chains().closed.iter().filter(|c| PART.contains(&c.layer.as_str())).collect();
    if each {
        let own = |layer: &str| if layer == "holes" { ChainSide::Inside } else { ChainSide::Outside };
        op.chain_overrides =
            part.iter().map(|c| ChainOverride { entity: "plate".into(), chain: c.id, side: Some(own(&c.layer)), reverse: false }).collect();
    }
    let picks = part.iter().map(|c| GeoSel { entity: "plate".into(), feature: FeatureSel::SketchChain(c.id) }).collect();
    h.execute(&world, CreateOperation::new(&world, "Cut", TORCH, SrcRef::Selection(picks), OpParams::PlasmaProfile(op)).expect("op"));
    h.execute(&world, GenerateOperation::new(&world, "Cut").map_err(|e| e.to_string())?);
    let op = model::find_by_name(&world, "Cut").expect("op");
    let mut wrong = faults(&model::toolpath_of(&world, &op).expect("toolpath").path.moves, &l.shapes, &PART, 0.75, 0.75);
    if operation::status_of(&world, &op) != OpStatus::Ok {
        wrong.push("it is not Ok".into());
    }
    wrong.extend(posting::post_setup_unwritten(&world).err().map(|e| format!("it does not post: {e}")));
    Ok(wrong)
}

#[test]
fn each_way_out_of_a_plasma_text_cuts_each_contour_right_and_posts() {
    for l in layouts() {
        for frames in 0..3 {
            let tag = format!("{}-{frames}", l.tag);
            let text = job(&tag, &l.dxf(true, frames), &l, false).expect_err("a line in the drawing");
            let mut ways = vec![("the drawing", job(&tag, &l.dxf(false, 0), &l, false))];
            if text.contains("(per-chain side)") {
                ways.push(("a side on each chain", job(&tag, &l.dxf(true, frames), &l, true)));
            }
            for (way, made) in ways {
                match made {
                    Ok(wrong) => assert!(wrong.is_empty(), "{tag}, {way}: {wrong:?}"),
                    // The torch enters a small hole at its centre, where this island stands: no way out cuts it.
                    Err(e) => assert!(l.tag == "island" && e.contains("is a small hole whose centre stands outside its own cut"), "{tag}, {way}: {e}"),
                }
            }
            for says in [
                "Close the gap in the drawing. ",
                "no part of an outline",
                "each closed contour of the part in one operation",
                "(per-chain side",
                "keeps clear of every closed contour and every open outline",
                FRAME,
            ] {
                assert!(text.contains(says), "{tag}: '{says}' is not in: {text}");
            }
            for not in ["is no safe way out", "two operations", "Inside or Outside"] {
                assert!(!text.contains(not), "{tag}: '{not}' is in: {text}");
            }
        }
    }
}

/// A part 3 mm inside a window that has a gap. The gap is the fault to repair, and the good drawing is cut.
#[test]
fn a_window_with_a_gap_is_told_to_be_closed_and_the_closed_one_is_cut_right() {
    let mut l = layouts().remove(3);
    assert_eq!(l.tag, "nested");
    let (outer, window, part) = ([20.0, 20.0, 180.0, 140.0], [50.0, 40.0, 150.0, 120.0], [53.0, 43.0, 147.0, 117.0]);
    l.shapes[2].form = super::dxf_sketch::layouts::Form::Rect(part);
    l.shapes.truncate(3);
    let open = lines("holes", &[[50.0, 40.0, 150.0, 40.0], [150.0, 40.0, 150.0, 120.0], [150.0, 120.0, 50.0, 120.0], [50.0, 120.0, 50.0, 40.05]]);
    let rest = sides("cut", outer, 0.0) + &sides("stays", part, 0.0);
    let text = job("gap", &drawing(&(rest.clone() + &open)), &l, false).expect_err("a window with a gap");
    assert!(text.contains("a gap of 0.050 mm") && text.contains("Close the gap in the drawing. ") && text.contains("(per-chain side"), "{text}");
    assert_eq!(job("closed", &drawing(&(rest + &sides("holes", window, 0.0))), &l, false), Ok(Vec::new()));
}

fn nearest_to_segments(moves: &[camcraft_app::cl::Move], segs: &[[f64; 4]]) -> f64 {
    use camcraft_app::cl::MoveKind;
    use camcraft_app::geometry::geo2d::{segment_gap, Point2};
    let mut best = f64::INFINITY;
    for m in moves.iter().filter(|m| m.kind != MoveKind::Rapid) {
        for (a, b) in m.chords(0.005) {
            let (p0, p1) = (Point2::new(a.x, a.y), Point2::new(b.x, b.y));
            for &[x0, y0, x1, y1] in segs {
                best = best.min(segment_gap(p0, p1, Point2::new(x0, y0), Point2::new(x1, y1)));
            }
        }
    }
    best
}

fn run_part_in_window(tag: &str, room: f64, open_window: bool) -> Result<(f64, Vec<camcraft_app::cl::Move>), String> {
    use camcraft_app::operation::{OpParams, PlasmaOp};
    let win_segs = [
        [50.0, 40.0, 150.0, 40.0],
        [150.0, 40.0, 150.0, 120.0],
        [150.0, 120.0, 50.0, 120.0],
        [50.0, 120.0, 50.0, if open_window { 40.05 } else { 40.0 }],
    ];
    let outer = sides("cut", [20.0, 20.0, 180.0, 140.0], 0.0);
    let win = lines("window", &win_segs);
    let part = sides("part", [50.0 + room, 40.0 + room, 150.0 - room, 120.0 - room], 0.0);
    let (dir, world, mut h) = setup_sketch_plasma_world(tag, &drawing(&(outer + &win + &part)));
    let _ = std::fs::remove_dir_all(&dir);
    let (_, sk) = sketch::find(&world, "plate").expect("plate");
    let part_id = sk.data.chains().by_layer("part")[0].id();
    let mut op = PlasmaOp {
        lead_in: 5.0,
        lead_out: 3.0,
        overburn: 0.0,
        feed: None,
        pierce_height: None,
        cut_height: None,
        pierce_delay: None,
        ..stock_plasma_op()
    };
    op.chain_overrides = vec![ChainOverride {
        entity: "plate".into(),
        chain: part_id,
        side: Some(ChainSide::Outside),
        reverse: false,
    }];
    let picks = vec![GeoSel { entity: "plate".into(), feature: FeatureSel::SketchChain(part_id) }];
    h.execute(&world, CreateOperation::new(&world, "Cut", TORCH, SrcRef::Selection(picks), OpParams::PlasmaProfile(op)).expect("op"));
    h.execute(&world, GenerateOperation::new(&world, "Cut").map_err(|e| e.to_string())?);
    let e = model::find_by_name(&world, "Cut").expect("op");
    let tp = model::toolpath_of(&world, &e).expect("toolpath");
    let near = nearest_to_segments(&tp.path.moves, &win_segs);
    posting::post_setup_unwritten(&world).map_err(|err| format!("post failed: {err}"))?;
    Ok((near, tp.path.moves.clone()))
}

#[test]
fn a_part_in_an_unpicked_open_or_closed_window_keeps_half_kerf_clear_or_refuses() {
    for open_window in [true, false] {
        for room in [1.5_f64, 3.0, 4.0] {
            let tag = format!("10293-{}-{room}", if open_window { "open" } else { "closed" });
            match run_part_in_window(&tag, room, open_window) {
                Ok((near, _)) => {
                    assert!(
                        near >= 0.75 - 0.025,
                        "{tag}: torch came within {near:.3} mm of unpicked window (must stay >= 0.75 mm or refuse)"
                    );
                }
                Err(why) => {
                    assert!(why.contains("window"), "{tag}: refusal must name window: {why}");
                }
            }
        }
    }
}

#[test]
fn a_part_with_six_mm_room_beside_an_unpicked_window_keeps_the_baseline_moves() {
    use camcraft_app::cl::MoveKind::{Feed, Rapid};
    const BASELINE_ROOM_6: &[(camcraft_app::cl::MoveKind, f64, f64, f64)] = &[
        (Rapid, 96.816901, 117.933099, 6.000000),
        (Feed, 100.000000, 114.750000, 6.000000),
        (Feed, 144.000000, 114.750000, 6.000000),
        (Feed, 144.137506, 114.737287, 6.000000),
        (Feed, 144.302704, 114.686200, 6.000000),
        (Feed, 144.576901, 114.479255, 6.000000),
        (Feed, 144.671326, 114.334397, 6.000000),
        (Feed, 144.730067, 114.171763, 6.000000),
        (Feed, 144.750000, 114.000000, 6.000000),
        (Feed, 144.750000, 46.000000, 6.000000),
        (Feed, 144.737287, 45.862494, 6.000000),
        (Feed, 144.686200, 45.697296, 6.000000),
        (Feed, 144.479255, 45.423099, 6.000000),
        (Feed, 144.334397, 45.328674, 6.000000),
        (Feed, 144.171763, 45.269933, 6.000000),
        (Feed, 144.000000, 45.250000, 6.000000),
        (Feed, 56.000000, 45.250000, 6.000000),
        (Feed, 55.862494, 45.262713, 6.000000),
        (Feed, 55.697296, 45.313800, 6.000000),
        (Feed, 55.423099, 45.520745, 6.000000),
        (Feed, 55.328674, 45.665603, 6.000000),
        (Feed, 55.269933, 45.828237, 6.000000),
        (Feed, 55.250000, 46.000000, 6.000000),
        (Feed, 55.250000, 114.000000, 6.000000),
        (Feed, 55.262713, 114.137506, 6.000000),
        (Feed, 55.313800, 114.302704, 6.000000),
        (Feed, 55.520745, 114.576901, 6.000000),
        (Feed, 55.665603, 114.671326, 6.000000),
        (Feed, 55.828237, 114.730067, 6.000000),
        (Feed, 56.000000, 114.750000, 6.000000),
        (Feed, 100.000000, 114.750000, 6.000000),
        (Feed, 101.909859, 116.659859, 6.000000),
        (Rapid, 101.909859, 116.659859, 26.000000),
    ];
    for open_window in [true, false] {
        let (_, moves) = run_part_in_window(&format!("10293-r6-{open_window}"), 6.0, open_window).expect("6mm clears");
        assert_eq!(moves.len(), BASELINE_ROOM_6.len(), "open={open_window}");
        for (i, (actual, &(kind, x, y, z))) in moves.iter().zip(BASELINE_ROOM_6).enumerate() {
            assert_eq!(actual.kind, kind, "open={open_window} move {i}");
            assert!(
                (actual.to.x - x).abs() < 1e-5 && (actual.to.y - y).abs() < 1e-5 && (actual.to.z - z).abs() < 1e-5,
                "open={open_window} move {i}: got ({}, {}, {}), expected ({x}, {y}, {z})",
                actual.to.x,
                actual.to.y,
                actual.to.z
            );
        }
    }
}

#[test]
fn a_saved_path_through_an_unpicked_window_reads_stale_and_does_not_post() {
    let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/plasma_unpicked_window_a384a3a.camproj");
    let text = std::fs::read_to_string(&fixture).expect("the recorded project");
    let world = camcraft_app::world::new_world();
    camcraft_app::project::open(&world, &text).expect("opens");
    let op = model::find_by_name(&world, "Cut").expect("op");
    assert_eq!(operation::status_of(&world, &op), OpStatus::Stale);
    let why = posting::post_setup(&world, &std::env::temp_dir().join("camcraft-10293-stale.nc"))
        .expect_err("stale path must not post");
    assert!(why.contains("regenerate before posting"), "{why}");
}

#[test]
fn a_standalone_centre_mark_or_bend_line_keeps_todays_rule() {
    let part = sides("cut", [0.0, 0.0, 100.0, 80.0], 0.0) + &sides("cut", [45.0, 35.0, 55.0, 45.0], 0.0);
    let marks = lines("marks", &[
        [50.0, 10.0, 50.0, 70.0], // single straight bend line crossing the cut box
        [20.0, 35.0, 30.0, 35.0], // crossed + centre mark
        [25.0, 30.0, 25.0, 40.0],
    ]);
    let dxf = drawing(&(part + &marks));
    // Side Auto still refuses because the drawing holds open lines on 'marks'.
    let (dir_auto, world_auto, mut h_auto) = setup_sketch_plasma_world("10293-mark-auto", &dxf);
    let _ = std::fs::remove_dir_all(&dir_auto);
    let picks = vec![GeoSel { entity: "plate".into(), feature: FeatureSel::SketchLayer("cut".into()) }];
    h_auto.execute(&world_auto, CreateOperation::new(&world_auto, "Cut", TORCH, SrcRef::Selection(picks.clone()), OpParams::PlasmaProfile(stock_plasma_op())).expect("op"));
    assert!(GenerateOperation::new(&world_auto, "Cut").is_err(), "Auto keeps today's refusal");

    // With explicit sides on the cut contours, standalone marks do not block the cut.
    let (dir, world, mut h) = setup_sketch_plasma_world("10293-mark-cut", &dxf);
    let _ = std::fs::remove_dir_all(&dir);
    let (_, sk) = sketch::find(&world, "plate").expect("plate");
    let mut closed: Vec<_> = sk.data.chains().closed.iter().filter(|c| c.layer == "cut").collect();
    closed.sort_by(|a, b| a.area.total_cmp(&b.area));
    assert_eq!(closed.len(), 2);
    let mut op = stock_plasma_op();
    op.chain_overrides = vec![
        ChainOverride { entity: "plate".into(), chain: closed[0].id, side: Some(ChainSide::Inside), reverse: false },
        ChainOverride { entity: "plate".into(), chain: closed[1].id, side: Some(ChainSide::Outside), reverse: false },
    ];
    h.execute(&world, CreateOperation::new(&world, "Cut", TORCH, SrcRef::Selection(picks), OpParams::PlasmaProfile(op)).expect("op"));
    h.execute(&world, GenerateOperation::new(&world, "Cut").expect("marks must not block cut"));
    let e = model::find_by_name(&world, "Cut").expect("op");
    assert_eq!(operation::status_of(&world, &e), OpStatus::Ok);
    posting::post_setup_unwritten(&world).expect("posts cleanly");
}
