//! #8172: an undersize wall deeper than a corner radius tool's flat. The
//! gouge check caps the cutting edge at the wall's distance from the axis
//! and holds the rest of its profile to the plain tolerance, so a bull
//! nose's dive into a floor is a gouge at every undersize the door takes,
//! and the generated programs at those values are still clean. Also: a
//! finish sequence at a negative stock keeps the floors of 0.
//!
//! Gate map (#8172): covers camcraft_sim::verify (solid, undersize_edge,
//! section) and camcraft_motion::machining2d (contour_region,
//! contour_finish).
//!
//! Provenance: our own fixtures (common::solid_part);
//! a negative wall allowance of published CAM practice, bounded by the
//! tool radius. No vendor material consulted.

use camcraft_app::cl::Move;
use camcraft_app::geo2d::{Loop, Point2, Region};
use camcraft_app::geometry::Point3;
use camcraft_app::machining2d::ContourFinish;
use camcraft_app::verify::{Cutter, Mode, VerifyContext, verify};

use super::*;

pub(super) fn world_of(facets: Vec<Triangle>, tool: &str) -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", Mesh::from_facets(facets)));
    let t = catalog().into_iter().find(|(n, _)| *n == tool).map(|(_, t)| t).expect("catalog");
    h.execute(&world, AddTool::new(&world, tool, t).expect("tool"));
    (world, h)
}

pub(super) fn params(leave: f64, step: f64, finish: Option<ContourFinish>) -> OpParams {
    let mut p = auto();
    if let OpParams::Contour { stock_to_leave, stepdown, finish: f, .. } = &mut p {
        (*stock_to_leave, *stepdown, *f) = (leave, step, finish);
    }
    p
}

/// Create and generate "C": the path and warnings, or why not.
pub(super) fn cut(world: &World, h: &mut History, tool: &str, src: SrcRef, p: OpParams) -> Result<(Toolpath, Vec<Warning>), String> {
    h.execute(world, CreateOperation::new(world, "C", tool, src, p).map_err(|e| format!("{e:?}"))?);
    h.execute(world, GenerateOperation::new(world, "C").map_err(|e| e.to_string())?);
    let e = model::find_by_name(world, "C").expect("op");
    let tp = model::toolpath_of(world, &e).ok_or("no path")?;
    if tp.path.moves.iter().all(|m| m.kind != MoveKind::Feed) {
        return Err(format!("no cut: {:?} {:?}", tp.warnings, tp.path.notes));
    }
    Ok((tp.path.clone(), tp.warnings.clone()))
}

pub(super) fn levels(t: &Toolpath) -> Vec<f64> {
    let mut z: Vec<f64> = t.moves.iter().filter(|m| m.kind == MoveKind::Feed).map(|m| (m.to.z * 1e6).round() / 1e6).collect();
    z.sort_by(|a, b| b.total_cmp(a));
    z.dedup();
    z
}

/// Gouges of a straight pass along the boss's +X wall of [`bossed_base`]
/// at `leave`, its centre `dx` further out, at Z 5 sunk `dive` into the
/// base top.
pub(super) fn pass_gouges(tool: &str, leave: f64, dx: f64, dive: f64) -> usize {
    let t = catalog().into_iter().find(|(n, _)| *n == tool).map(|(_, t)| t).expect("catalog");
    let geom = t.geom();
    let (x, z) = (10.0 + geom.radius + leave + dx, 5.0 - dive);
    let pass = Toolpath::new(vec![
        Move::new(MoveKind::Rapid, Point3::new(x, -20.0, 30.0), Point3::new(x, -20.0, 5.5), None),
        Move::new(MoveKind::Feed, Point3::new(x, -20.0, 5.5), Point3::new(x, -20.0, z), Some(200.0)),
        Move::new(MoveKind::Feed, Point3::new(x, -20.0, z), Point3::new(x, 20.0, z), Some(800.0)),
    ]);
    let facets = bossed_base();
    let square = |p: &[P2]| Loop::new(p.iter().map(|&(x, y)| Point2::new(x, y)).collect()).expect("loop");
    let region = Region::new(vec![square(&rect(-10.0, -10.0, 10.0, 10.0))]).expect("region");
    gouges(&verify(&pass, &VerifyContext {
        region: &region, model: Some(&facets), tool: &geom, cutter: Some(Cutter::of(&t)),
        mode: Mode::Boundary, stock_top_z: 10.0, clearance_z: 30.0, stock_to_leave: leave,
        gouge_tol: 0.01, z_tol: 1e-6, ..Default::default()
    }))
}

#[test]
fn a_bull_nose_dive_into_the_floor_is_a_gouge_at_every_undersize() {
    // Deeper than the flat (r - R1), where a radial grant alone hid the
    // dive, and the shallower values that were always caught.
    // #8172: the last value is the deepest the door takes (the radius less
    // 1.5 times the 0.01 mm tolerance).
    for (tool, leaves) in [("BB-1000-R1", [-0.5, -3.9, -4.1, -4.5, -4.9, -4.985]), ("BB-0600-R1", [-0.5, -1.9, -2.1, -2.5, -2.9, -2.985])] {
        for leave in leaves {
            assert_eq!(pass_gouges(tool, leave, 0.0, 0.0), 0, "{tool} {leave}: on the floor beside the undersize wall is clean");
            assert!(pass_gouges(tool, leave, -0.05, 0.0) > 0, "{tool} {leave}: 0.05 mm past the undersize wall is a gouge");
            for (dx, dive) in [(0.0, 0.02), (0.0, 0.05), (0.0, 0.1), (0.0, 0.5), (3.0, 0.1), (3.0, 0.3)] {
                assert!(pass_gouges(tool, leave, dx, dive) > 0, "{tool} {leave}: a {dive} mm dive {dx} mm off the wall is a gouge");
            }
        }
    }
}

#[test]
fn a_bull_nose_program_at_a_deep_undersize_is_clean() {
    for (tool, leave) in [("BB-1000-R1", -4.5), ("BB-1000-R1", -4.9), ("BB-0600-R1", -2.9), ("BB-1000-R1", -0.5)] {
        for whole in [true, false] {
            let (world, mut h) = world_of(bossed_base(), tool);
            let src = if whole { SrcRef::Entity("part".into()) } else { SrcRef::Selection(top_face(&world, 10.0)) };
            let (t, w) = cut(&world, &mut h, tool, src, params(leave, 2.5, None)).expect("an undersize bull nose contour generates");
            assert_eq!(gouges(&w), 0, "{tool} {leave} whole {whole}: {w:?}");
            let lo = t.moves.iter().filter(|m| m.kind == MoveKind::Feed).map(|m| m.to.z).fold(f64::INFINITY, f64::min);
            let floor = if whole { 0.0 } else { 5.0 };
            assert!((lo - floor).abs() < EPS, "{tool} {leave} whole {whole}: the floor stays at Z {floor} ({lo})");
        }
    }
}

#[test]
fn a_finish_sequence_at_an_undersize_keeps_the_floors_of_zero() {
    let mut at = Vec::new();
    for leave in [0.0, -0.05] {
        let (world, mut h) = world_of(bossed_base(), TOOL);
        let (t, w) = cut(&world, &mut h, TOOL, SrcRef::Entity("part".into()), params(leave, 2.5, Some(ContourFinish::DEFAULT)))
            .expect("the whole model with a finish sequence generates");
        assert_eq!(gouges(&w), 0, "leave {leave}: {w:?}");
        at.push(levels(&t));
    }
    assert_eq!(at[0], at[1], "the undersize moves no floor of the finish sequence");
}
