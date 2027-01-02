//! #9789: follow-up pins for `sliced_stock_capsule` (#9655 / #9590).
//! Covers: cleared floor under the cutter surface at a terminal leaf (item 1),
//! cut-before-rapid ordering (item 2), square-budget fail-closed and a square
//! reaching past the outline (item 3), and ball / bull-nose cutters (item 4).
//! Provenance: our own synthetic 60 mm leaning cube fixtures.

use super::*;
use crate::cl::{Move, MoveKind, Toolpath};
use crate::geo2d::{Loop, Region};
use crate::geometry::cube;
use crate::verify::probe::Cutter;
use crate::verify::{Mode, ToolGeom, Warning, verify};

/// A 60 mm cube leaning 20 degrees about X (gentle +Y face rises away from the widest edge).
fn leaning_20deg_cube() -> (Vec<Triangle>, Point3, f64, Region) {
    let raw = cube(Point3::new(-30.0, -30.0, -30.0), Point3::new(30.0, 30.0, 30.0));
    let (sx, cx) = (-20.0_f64).to_radians().sin_cos();
    let rot = |p: Point3| Point3::new(p.x, p.y * cx - p.z * sx, p.y * sx + p.z * cx);
    let block: Vec<Triangle> = raw.facets.iter().map(|t| Triangle::new(rot(t.a), rot(t.b), rot(t.c))).collect();
    let pts = || block.iter().flat_map(|t| [t.a, t.b, t.c]);
    let edge = pts().max_by(|a, b| a.y.total_cmp(&b.y)).expect("edge");
    let top = pts().map(|p| p.z).fold(f64::NEG_INFINITY, f64::max);
    let y_out = edge.y - 1.5;
    let outline = Region::new(vec![
        Loop::new(vec![Point2::new(-30.0, -30.0), Point2::new(30.0, -30.0), Point2::new(30.0, y_out), Point2::new(-30.0, y_out)])
            .expect("loop"),
    ])
    .expect("region");
    (block, edge, top, outline)
}

fn tool_geom(dia: f64, nose_r: f64) -> ToolGeom {
    let r = dia * 0.5;
    ToolGeom { radius: r, nose_radius: nose_r, flute_len: 40.0, shank_radius: r, shank_len: 30.0, holder_radius: r, holder_len: 30.0 }
}

fn judged(moves: Vec<Move>, block: &[Triangle], outline: &Region, top: f64, tool: &ToolGeom) -> Vec<Warning> {
    let cx = VerifyContext {
        region: outline,
        stock: Some(outline),
        stock_facets: Some(block),
        tool,
        cutter: Some(Cutter { corner_r: tool.nose_radius, ..Cutter::flat(tool) }),
        mode: Mode::Area,
        stock_top_z: top,
        clearance_z: 100.0,
        gouge_tol: 0.01,
        z_tol: 1e-6,
        ..VerifyContext::default()
    };
    verify(&Toolpath { moves, ..Toolpath::default() }, &cx)
        .into_iter()
        .filter(|w| matches!(w, Warning::RapidInStock { .. }))
        .collect()
}

/// Item 1: a rapid over a floor cut by an earlier move of the same operation
/// stays clear when the cut floor stands under the cutter surface (including
/// a ball cutter whose `min_tip` lies below `sub_tip` at the terminal leaf),
/// and is held when uncut metal remains between the tip and the floor.
#[test]
fn cut_floor_under_tip_stays_clear_and_metal_below_floor_is_held() {
    let (block, edge, top, outline) = leaning_20deg_cube();
    let ball = tool_geom(20.0, 10.0);
    let floor = edge.z - 2.0;
    // At rho = 2 mm from the edge, the 20 mm ball lifts only ~0.20 mm, so a hop at
    // floor - 1.0 dips ~0.80 mm into uncut metal between the tip and the cut floor.
    let y = edge.y + 2.0;
    let cut = Move::new(MoveKind::Feed, Point3::new(-40.0, y, floor), Point3::new(40.0, y, floor), Some(500.0));
    let clear_hop = Move::new(MoveKind::Rapid, Point3::new(-40.0, y, floor + 1.0), Point3::new(40.0, y, floor + 1.0), None);
    assert_eq!(judged(vec![cut, clear_hop], &block, &outline, top, &ball), vec![], "hop 1 mm above cut floor is clear");

    let low_hop = Move::new(MoveKind::Rapid, Point3::new(-40.0, y, floor - 1.0), Point3::new(40.0, y, floor - 1.0), None);
    assert_eq!(judged(vec![cut, low_hop], &block, &outline, top, &ball), vec![Warning::RapidInStock { at: 1 }], "hop below floor is held");

    // Pre-read #8195150130 row 1 + NeoTech decision: with a 20 mm ball on y = edge.y + 4.996,
    // the cut surface at the edge is floor + 1.3374 mm, NOT tip `floor`. So a hop at
    // floor - 1.3405 (surface floor - 0.0031 mm) sits inside uncut metal left by the ball
    // and must STAY HELD under the farthest-corner cut-surface check.
    let y_leaf = edge.y + 4.996;
    let cut_leaf = Move::new(MoveKind::Feed, Point3::new(-40.0, y_leaf, floor), Point3::new(40.0, y_leaf, floor), Some(500.0));
    let hop_leaf = Move::new(MoveKind::Rapid, Point3::new(-40.0, y_leaf, floor - 1.3405), Point3::new(40.0, y_leaf, floor - 1.3405), None);
    assert_eq!(
        judged(vec![cut_leaf, hop_leaf], &block, &outline, top, &ball),
        vec![Warning::RapidInStock { at: 1 }],
        "ball hop under the rim surface of the prior ball cut stays held"
    );

    // NeoTech decision on #9915: a rapid at the rim of a ball cut stays held
    // because the cut surface at the farthest corner rises above the hop surface.
    let y_rim_cut = edge.y + 8.0;
    let cut_rim = Move::new(MoveKind::Feed, Point3::new(-40.0, y_rim_cut, floor), Point3::new(40.0, y_rim_cut, floor), Some(500.0));
    let hop_rim = Move::new(MoveKind::Rapid, Point3::new(-40.0, edge.y + 2.0, floor + 0.5), Point3::new(40.0, edge.y + 2.0, floor + 0.5), None);
    assert_eq!(
        judged(vec![cut_rim, hop_rim], &block, &outline, top, &ball),
        vec![Warning::RapidInStock { at: 1 }],
        "rapid at the rim of a ball cut must stay held"
    );
}

/// Item 2: only cuts BEFORE the rapid count; a cut over the same track AFTER
/// the rapid must not acquit it.
#[test]
fn cut_after_rapid_does_not_acquit_it() {
    let (block, edge, top, outline) = leaning_20deg_cube();
    let flat = tool_geom(20.0, 0.0);
    let z = edge.z - 2.0;
    let y = edge.y + 8.0;
    let hop = Move::new(MoveKind::Rapid, Point3::new(-40.0, y, z), Point3::new(40.0, y, z), None);
    let later_cut = Move::new(MoveKind::Feed, Point3::new(-40.0, y, z), Point3::new(40.0, y, z), Some(500.0));
    assert_eq!(judged(vec![hop, later_cut], &block, &outline, top, &flat), vec![Warning::RapidInStock { at: 0 }]);
}

/// Item 3: exhausting the square budget fails closed (held), and a square
/// reaching past the sliced outline with uncut metal in it is held.
#[test]
fn exhausted_square_budget_fails_closed_and_square_past_outline_holds() {
    let (block, edge, top, outline) = leaning_20deg_cube();
    let flat = tool_geom(20.0, 0.0);
    let floor = edge.z - 2.0;
    let y = edge.y + 8.0;
    // A hop over a cut floor has uncut facets above `low` (so it enters the quadtree),
    // clears under the normal budget, and fails closed when the square budget is 0.
    let cut = Move::new(MoveKind::Feed, Point3::new(-40.0, y, floor), Point3::new(40.0, y, floor), Some(500.0));
    let clear = Move::new(MoveKind::Rapid, Point3::new(-40.0, y, floor + 1.0), Point3::new(40.0, y, floor + 1.0), None);
    assert_eq!(judged(vec![cut, clear], &block, &outline, top, &flat), vec![], "normal budget clears");
    capsule::TEST_SQUARE_LIMIT.with(|c| c.set(Some(0)));
    let exhausted = judged(vec![cut, clear], &block, &outline, top, &flat);
    capsule::TEST_SQUARE_LIMIT.with(|c| c.set(None));
    assert_eq!(exhausted, vec![Warning::RapidInStock { at: 1 }], "exhausted budget fails closed");

    // A rapid whose disc overlaps the outline edge into uncut metal past it is held.
    let past_outline = Move::new(MoveKind::Rapid, Point3::new(-40.0, edge.y + 10.0 - 1.0, edge.z - 5.0), Point3::new(40.0, edge.y + 10.0 - 1.0, edge.z - 5.0), None);
    assert_eq!(judged(vec![past_outline], &block, &outline, top, &flat), vec![Warning::RapidInStock { at: 0 }]);
}

/// Item 4: ball and bull-nose cutters each have one clear and one held row.
#[test]
fn ball_and_bull_nose_cutters_clear_above_and_hold_in_metal() {
    let (block, edge, top, outline) = leaning_20deg_cube();
    let y = edge.y + 10.0 - 1.0;
    for (name, nose_r, clear_dz, hit_dz) in [
        ("ball", 10.0, -0.5, -5.0),
        ("bull_nose", 3.0, 0.5, -5.0),
    ] {
        let tool = tool_geom(20.0, nose_r);
        let clear = Move::new(MoveKind::Rapid, Point3::new(-40.0, y, edge.z + clear_dz), Point3::new(40.0, y, edge.z + clear_dz), None);
        let hit = Move::new(MoveKind::Rapid, Point3::new(-40.0, y, edge.z + hit_dz), Point3::new(40.0, y, edge.z + hit_dz), None);
        assert_eq!(judged(vec![clear], &block, &outline, top, &tool), vec![], "{name} clear");
        assert_eq!(judged(vec![hit], &block, &outline, top, &tool), vec![Warning::RapidInStock { at: 0 }], "{name} hit");
    }
}
