//! #4308: the finish sequence on whole-model sources (the model and the
//! stock): each radial band cuts every ring and every depth level of the
//! source fresh at its own allowance, in band order, with the floor held
//! at the operation's stock to leave.
//! Provenance: the public issue contract and the synthetic block of the
//! parent suite.
//! Gate map: covers app::operation (generate), motion::machining2d
//! (contour_finish, contour_whole), sim::verify.

use super::*;

fn whole(finish: Option<ContourFinish>, finish_feed: Option<f64>, leave: f64, bottom: f64) -> OpParams {
    let mut params = contour(finish, finish_feed, 0);
    if let OpParams::Contour { side, stock_to_leave, bottom_z, .. } = &mut params {
        *side = Side::Auto;
        *stock_to_leave = leave;
        *bottom_z = Height::fixed(bottom);
    }
    params
}

fn model() -> SrcRef {
    SrcRef::Entity("part".into())
}

/// The wall cuts of a path: its feed moves longer than 2 mm in XY. The
/// leads are left out: the fence of each band's lead room against the
/// rings of the other bands can shorten a lead (#2677).
fn body<'a>(moves: impl Iterator<Item = &'a camcraft_app::cl::Move>) -> Vec<(Point3, Point3)> {
    let long = |m: &&camcraft_app::cl::Move| (m.from.x - m.to.x).hypot(m.from.y - m.to.y) > 2.0;
    moves.filter(|m| m.kind == MoveKind::Feed).filter(long).map(|m| (m.from, m.to)).collect()
}

/// The long straight cuts of a band: the gap of each from its wall (the
/// hole's wall inside, the block's outer wall outside), with its Z.
fn walls(moves: &[&camcraft_app::cl::Move]) -> (Vec<f64>, Vec<f64>, Vec<f64>) {
    let mut hole = Vec::new();
    let mut outer = Vec::new();
    let mut zs = Vec::new();
    let long = moves.iter().filter(|m| m.arc.is_none() && (m.from.z - m.to.z).abs() < 1e-9);
    for m in long.filter(|m| (m.from.x - m.to.x).abs() > 5.0 || (m.from.y - m.to.y).abs() > 5.0) {
        let c = m.to.x.abs().max(m.to.y.abs());
        if c < H { hole.push(H - c) } else { outer.push(c - 20.0) }
        zs.push(m.to.z);
    }
    for v in [&mut hole, &mut outer, &mut zs] {
        v.sort_by(f64::total_cmp);
        v.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
    }
    (hole, outer, zs)
}

#[test]
fn the_whole_model_takes_every_radial_band_over_all_rings_and_levels() {
    let (world, _h) = world();
    let f = ContourFinish { allowance: 0.3, passes: 1, spring_passes: 0, at_final_depth: false };
    let path = generate(&world, model(), whole(Some(f), Some(650.0), 0.0, FLOOR)).expect("the model takes the bands");
    let feeds: Vec<usize> =
        path.moves.iter().enumerate().filter(|(_, m)| m.kind == MoveKind::Feed).map(|(i, _)| i).collect();
    let first_finish = feeds.iter().position(|&i| path.moves[i].feed == Some(650.0)).expect("a finishing move");
    assert!(first_finish > 0, "the rough band comes first");
    let rough: Vec<_> = feeds[..first_finish].iter().map(|&i| &path.moves[i]).collect();
    let finish: Vec<_> = feeds[first_finish..].iter().map(|&i| &path.moves[i]).collect();
    assert!(finish.iter().all(|m| m.feed == Some(650.0)), "every finishing cut rides the finish feed");
    // Both rings and both depth levels in each band, at the band's gap.
    let (hole, outer, zs) = walls(&rough);
    assert!(hole.len() == 1 && (hole[0] - (R + 0.3)).abs() < 1e-6, "rough hole ring at r + S + A: {hole:?}");
    assert!(outer.len() == 1 && (outer[0] - (R + 0.3)).abs() < 1e-6, "rough outer ring at r + S + A: {outer:?}");
    assert!(zs.len() >= 2, "the rough band cuts every level: {zs:?}");
    let (hole, outer, fzs) = walls(&finish);
    assert!(hole.len() == 1 && (hole[0] - R).abs() < 1e-6, "finishing hole ring at r + S: {hole:?}");
    assert!(outer.len() == 1 && (outer[0] - R).abs() < 1e-6, "finishing outer ring at r + S: {outer:?}");
    assert_eq!(fzs, zs, "the finishing band cuts the same levels");
    // The tool reaches clearance between the two bands.
    let (a, b) = (feeds[first_finish - 1], feeds[first_finish]);
    assert!(path.moves[a..b].iter().any(|m| (m.to.z - 40.0).abs() < 1e-9), "no keep-down link across bands");
    // The finishing band cuts the walls of the plain whole-model contour.
    let plain = generate(&world, model(), whole(None, None, 0.0, FLOOR)).expect("plain");
    assert_eq!(body(finish.iter().copied()), body(plain.moves.iter()), "the last band is the whole model at S");
}

#[test]
fn the_finish_allowance_never_moves_the_floor_of_the_whole_model() {
    let (world, _h) = world();
    // The hole's blind floor at FLOOR stops the hole ring above Bottom Z.
    let hole_floor = |p: &Toolpath| {
        let inside = p.moves.iter().filter(|m| m.kind == MoveKind::Feed && m.to.x.abs().max(m.to.y.abs()) < H);
        inside.map(|m| m.to.z).fold(f64::INFINITY, f64::min)
    };
    let plain = generate(&world, model(), whole(None, None, 0.5, 0.0)).expect("plain");
    let base = hole_floor(&plain);
    assert!((FLOOR + 0.5 - 1e-9..FLOOR + 5.0).contains(&base),"the hole ring stops on its floor: {base}");
    for a in [0.0, 0.3, 1.2] {
        let f = ContourFinish { allowance: a, passes: 2, spring_passes: 1, at_final_depth: false };
        let path = generate(&world, model(), whole(Some(f), None, 0.5, 0.0)).expect("bands");
        assert!((hole_floor(&path) - base).abs() < 1e-9, "allowance {a} moved the floor");
    }
}

#[test]
fn the_stock_source_takes_the_bands() {
    let (world, _h) = world();
    let f = ContourFinish { allowance: 0.3, passes: 1, spring_passes: 0, at_final_depth: false };
    let plain = generate(&world, SrcRef::Stock, whole(None, None, 0.0, FLOOR)).expect("plain stock contour");
    let path = generate(&world, SrcRef::Stock, whole(Some(f), Some(650.0), 0.0, FLOOR)).expect("stock bands");
    let fin = body(path.moves.iter().filter(|m| m.feed == Some(650.0)));
    assert_eq!(fin, body(plain.moves.iter()), "the finishing band cuts the walls of the plain stock contour");
    let rough = path.moves.iter().filter(|m| m.kind == MoveKind::Feed && m.feed == Some(1200.0)).count();
    assert!(rough > 0, "the rough band cuts before it");
}

#[test]
fn whole_model_sources_without_a_finish_sequence_keep_their_moves() {
    let (world, _h) = world();
    for src in [model(), SrcRef::Stock] {
        let plain = generate(&world, src.clone(), whole(None, None, 0.0, FLOOR)).expect("plain");
        let fed = generate(&world, src, whole(None, Some(650.0), 0.0, FLOOR)).expect("finish feed alone");
        assert_eq!(plain.moves, fed.moves, "a disabled finish sequence leaves the whole-model path unchanged");
    }
}

#[test]
fn final_depth_reads_the_complete_stock_lowered_by_an_earlier_face_before_first_plan() {
    use super::super::contour_arc_thin_dive::{TOP, TOOL, job};
    use camcraft_app::commands::{ChangeTool, GenerateOperation};
    use camcraft_app::posting;
    use camcraft_app::tools::Tool;

    for src in [model(), SrcRef::Stock] {
        for faced in [None, Some(27.0), Some(TOP)] {
            let (world, mut h, mut op) = job(28.0, true);
            let entity = model::find_by_name(&world, TOOL).expect("tool");
            let tool = model::tool_of(&world, &entity).expect("tool definition");
            h.execute(&world, ChangeTool::new(&world, TOOL, Tool { flute_len: 6.0, ..tool }).expect("short flute"));
            if let OpParams::Contour { finish, top_z, bottom_z, stepdown, .. } = &mut op.params {
                *finish = Some(ContourFinish { allowance: 0.3, passes: 1, spring_passes: 0, at_final_depth: true });
                *top_z = Height::fixed(TOP);
                *bottom_z = Height::fixed(20.0);
                *stepdown = 5.0;
            }
            op.src = src.clone();
            if let Some(z) = faced {
                let face = OpParams::Face {
                    floor_stock: 0.0, holes: Default::default(), blend_turns: false, blend_radius: None,
                    tilt: None, stepover: 6.0, clearance_z: Height::fixed(38.0), cut_z: Height::fixed(z),
                    top_z: None, stepdown: None, feed: 1200.0, plunge_feed: 300.0, climb: true, picks: Default::default(),
                };
                h.execute(&world, CreateOperation::new(&world, "Face", TOOL, SrcRef::Stock, face).expect("face"));
                h.execute(&world, GenerateOperation::new(&world, "Face").expect("generate face"));
            }
            h.execute(&world, CreateOperation::new(&world, "OP", TOOL, src.clone(), op.params.clone()).expect("create"));
            let planned = operation::generate(&world, &op, "OP").map_err(|e| e.to_string());
            if faced == Some(TOP) {
                let (path, _) = planned.unwrap_or_else(|e| panic!("{src:?}, Face Z{faced:?}: {e}"));
                assert_eq!(TOP - 20.0, 5.0, "Face Z{TOP} leaves 5.000 mm to Bottom Z20");
                assert!(path.moves.iter().any(|m| m.kind == MoveKind::Feed && (m.to.z - 20.0).abs() < 1e-6));
                h.execute(&world, GenerateOperation::new(&world, "OP").expect("generate contour"));
                posting::post_setup_unwritten(&world).unwrap_or_else(|e| panic!("{src:?}: held: {e}"));
            } else {
                let err = planned.expect_err("raw or partially lowered stock exceeds flute").to_string();
                assert!(err.contains("Finish at final depth: cutter flute length"), "{src:?}, Face Z{faced:?}: {err}");
                let depth = if faced.is_some() { 7.0 } else { 8.0 };
                assert!(err.contains(&format!("full depth {depth:.3} mm")), "{src:?}, Face Z{faced:?}: {err}");
            }
        }
    }
}

#[test]
fn final_depth_off_keeps_the_raw_stock_path_with_a_short_flute() {
    use super::super::contour_arc_thin_dive::{TOP, TOOL, job};
    use camcraft_app::commands::ChangeTool;
    use camcraft_app::tools::Tool;

    for src in [model(), SrcRef::Stock] {
        let (world, mut h, mut op) = job(28.0, true);
        let entity = model::find_by_name(&world, TOOL).expect("tool");
        let tool = model::tool_of(&world, &entity).expect("tool definition");
        h.execute(&world, ChangeTool::new(&world, TOOL, Tool { flute_len: 6.0, ..tool }).expect("short flute"));
        if let OpParams::Contour { finish, top_z, bottom_z, stepdown, .. } = &mut op.params {
            *finish = Some(ContourFinish { allowance: 0.3, passes: 1, spring_passes: 0, at_final_depth: false });
            *top_z = Height::fixed(TOP);
            *bottom_z = Height::fixed(20.0);
            *stepdown = 5.0;
        }
        op.src = src.clone();
        h.execute(&world, CreateOperation::new(&world, "OP", TOOL, src.clone(), op.params.clone()).expect("create"));
        let (path, _) = operation::generate(&world, &op, "OP").unwrap_or_else(|e| panic!("{src:?}: {e}"));
        assert!(path.moves.iter().any(|m| m.kind == MoveKind::Feed && (m.to.z - 20.0).abs() < 1e-6));
    }
}
