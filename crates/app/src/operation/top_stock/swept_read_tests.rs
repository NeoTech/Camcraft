//! #7370: pins of the capsules of one XY arc: they hold the whole sweep of
//! the disc, and they stay near it.

use super::*;
use crate::cl::MoveKind;
use crate::machining3d::Entry3D;

/// Each arc of a radius and a turn, in both directions: each point of the
/// arc is in a capsule with its whole disc, and no capsule is more than a
/// chord error wider than the disc.
#[test]
fn the_capsules_of_an_arc_hold_its_sweep_and_stay_near_it() {
    let r = 3.0;
    for (rad, turn) in [(59.33, 0.05), (59.33, 0.001), (59.33, 3.0), (2.0, 0.4), (2.0, 3.1), (2.0, 3.2), (10.0, 6.2), (0.5, 1.5), (5000.0, 0.002)] {
        for ccw in [true, false] {
            let dir = if ccw { 1.0 } else { -1.0 };
            let at = |t: f64| Point3::new(7.0 + rad * (0.7 + dir * t).cos(), -4.0 + rad * (0.7 + dir * t).sin(), 36.0);
            let mv = Move::new(MoveKind::Feed, at(0.0), at(turn), Some(100.0)).with_arc_in(Point2::new(7.0, -4.0), ccw, ArcPlane::Xy);
            assert!(mv.arc.is_some());
            assert!((arc_turn(&mv) - turn).abs() < 1e-6, "R{rad} turn {turn} ccw {ccw}: {}", arc_turn(&mv));
            let caps = chord_sweeps(&mv, r, arc_turn(&mv)).expect("capsules");
            assert!(caps.iter().all(|c| c.r < r + 0.02), "R{rad} turn {turn}: {:?}", caps[0]);
            for k in 0..=500 {
                let p = at(turn * f64::from(k) / 500.0);
                let held = caps.iter().any(|c| {
                    let (dx, dy) = (c.b.x - c.a.x, c.b.y - c.a.y);
                    let len2 = dx * dx + dy * dy;
                    let t = if len2 > 0.0 { (((p.x - c.a.x) * dx + (p.y - c.a.y) * dy) / len2).clamp(0.0, 1.0) } else { 0.0 };
                    (p.x - c.a.x - dx * t).hypot(p.y - c.a.y - dy * t) + r <= c.r + 1e-9
                });
                assert!(held, "R{rad} turn {turn} ccw {ccw}: point {k} is out of the capsules");
            }
        }
    }
}

/// A path of more capsules than the bound is too long; at the bound it is
/// read.
#[test]
fn a_read_holds_no_more_capsules_than_its_bound() {
    let grid = crate::stock_sim::Dexel::block(-10.0, -10.0, 10.0, 10.0, 36.5, 0.5).expect("grid");
    let mut prior = PriorCell::of_grids(Some(grid), None);
    let step = |k: u32| Point3::new(f64::from(k), 0.0, 36.0);
    let path = Toolpath::new((0..5).map(|k| Move::new(MoveKind::Feed, step(k), step(k + 1), Some(100.0))).collect());
    assert_eq!(sweep_top_within(&path, 1.0, &mut prior, 5), SweptTop::Top(36.5));
    assert_eq!(sweep_top_within(&path, 1.0, &mut prior, 4), SweptTop::TooLong);
}

#[test]
fn an_arc_that_ends_where_it_starts_counts_a_full_turn() {
    let p = Point3::new(5.0, 0.0, 36.0);
    let mut mv = Move::new(MoveKind::Feed, p, p, Some(100.0));
    mv.arc = Some(crate::cl::ArcMove { center: Point2::new(0.0, 0.0), ccw: true, plane: ArcPlane::Xy });
    assert_eq!(arc_turn(&mv), TAU);
    let caps = chord_sweeps(&mv, 3.0, arc_turn(&mv)).expect("capsules");
    assert!(caps.iter().map(|c| c.r).fold(0.0, f64::max) >= 13.0, "the whole circle is held: {caps:?}");
}

/// #7370: each bound of the read for a drawing, an open boundary and an open
/// run: the entry, the transition, the depth of the plan under Top against
/// one stepdown and one tool radius, the tool, and a part under the moves.
#[test]
fn the_read_of_the_new_sources_has_its_bounds() {
    let base = crate::operation::seed_params(crate::operation::OpType::Contour.ordinal());
    let set = |entry, stepdown: f64, transition| {
        let mut p = base.clone();
        if let OpParams::Contour { entry: e, stepdown: s, links, side, .. } = &mut p {
            (*e, *s, links.transition, *side) = (entry, stepdown, transition, crate::machining2d::Side::Outside);
            (links.level, links.pass) = (crate::links::Link::Auto, crate::links::Links::PLANAR.pass);
        }
        if let OpParams::Contour { lead, tolerance, .. } = &mut p {
            (*lead, *tolerance) = (crate::machining2d::Lead::None, 0.01);
        }
        p
    };
    let at = |x: f64, z: f64| Point3::new(x, 0.0, z);
    let path = |z: f64| Toolpath::new(vec![Move::new(MoveKind::Feed, at(0.0, z), at(10.0, z), Some(100.0))]);
    let listed = |p: &OpParams, z: f64, r: f64, kind| reads_new_source(p, true, kind, &path(z), Some(36.5), r);
    let plain = set(Entry3D::Plunge, 2.0, None);
    assert!(listed(&plain, 36.0, 3.0, ToolKind::EndMill), "{plain:?}");
    assert!(listed(&set(Entry3D::Ramp, 2.0, None), 36.0, 3.0, ToolKind::BullNose));
    assert!(!listed(&set(Entry3D::Arc, 2.0, None), 36.0, 3.0, ToolKind::EndMill), "Arc entry");
    assert!(!listed(&set(Entry3D::Plunge, 2.0, Some(Entry3D::Plunge)), 36.0, 3.0, ToolKind::EndMill), "a stated transition");
    assert!(listed(&plain, 34.5, 3.0, ToolKind::EndMill), "one stepdown deep");
    assert!(!listed(&plain, 34.4, 3.0, ToolKind::EndMill), "deeper than a stepdown");
    let tall = set(Entry3D::Plunge, 9.0, None);
    assert!(listed(&tall, 33.5, 3.0, ToolKind::EndMill), "one radius deep");
    assert!(!listed(&tall, 33.4, 3.0, ToolKind::EndMill), "deeper than the radius");
    assert!(!listed(&plain, 36.0, 3.0, ToolKind::BallNose), "a ball end");
    assert!(!reads_new_source(&plain, true, ToolKind::EndMill, &path(36.0), None, 3.0), "no Top Z");

    // A wall up to Z36 along y = 0..1: a move on Z36.0 along y = 4 passes it
    // (R3), one at y = 2 cuts into it.
    let wall = vec![
        Triangle::new(Point3::new(0.0, 0.0, 37.0), Point3::new(10.0, 0.0, 37.0), Point3::new(10.0, 1.0, 37.0)),
        Triangle::new(Point3::new(0.0, 0.0, 37.0), Point3::new(10.0, 1.0, 37.0), Point3::new(0.0, 1.0, 37.0)),
    ];
    let read = |part: &[Triangle], others: [&[Triangle]; 2], y: f64, center_cutting: bool| {
        let stock = LevelStock { upright: true, boxed: true, declared: None, part, analytic: true, top: Some(36.5), tool_r: 3.0, doubt: None, along: false };
        let run = Toolpath::new(vec![Move::new(MoveKind::Feed, Point3::new(0.0, y, 36.0), Point3::new(10.0, y, 36.0), Some(100.0))]);
        stock.new_source_along(&plain, true, (center_cutting, ToolKind::EndMill), &run, others)
    };
    let none: [&[Triangle]; 2] = [&[], &[]];
    assert!(read(&wall, none, 4.01, true), "the tool passes the part");
    assert!(!read(&wall, none, 3.5, true), "the tool cuts into the part");
    assert!(!read(&[], [&wall, &[]], 3.5, true), "into a part of the setup");
    assert!(!read(&[], [&[], &wall], 3.5, true), "into a part beside it");
    assert!(!read(&wall, none, 4.01, false), "a tool that cannot plunge");
}

/// #7370: the facets that the read of the parts leaves out are the ones that
/// stand under the move or beside its box, and no other.
#[test]
fn a_facet_is_left_out_only_under_the_move_or_beside_it() {
    let tri = |x: f64, y: f64, z: f64| Triangle::new(Point3::new(x, y, z), Point3::new(x + 1.0, y, z), Point3::new(x, y + 1.0, z));
    let at = (Point2::new(0.0, 0.0), Point2::new(10.0, 10.0));
    let meets = |t: &Triangle| can_meet(t, at, 36.0);
    assert!(meets(&tri(4.0, 4.0, 37.0)));
    assert!(!meets(&tri(4.0, 4.0, 36.0)), "not over the move");
    for (x, y) in [(-0.5, 4.0), (9.5, 4.0), (4.0, -0.5), (4.0, 9.5)] {
        assert!(meets(&tri(x, y, 37.0)), "over the edge of the box at {x}, {y}");
    }
    for (x, y) in [(-1.5, 4.0), (10.5, 4.0), (4.0, -1.5), (4.0, 10.5)] {
        assert!(!meets(&tri(x, y, 37.0)), "beside the box at {x}, {y}");
    }
    let wide = Triangle::new(Point3::new(-50.0, -50.0, 37.0), Point3::new(80.0, -50.0, 37.0), Point3::new(0.0, 90.0, 37.0));
    assert!(meets(&wide), "a facet round the whole box");
    let steep = Triangle::new(Point3::new(1.0, 1.0, 0.0), Point3::new(2.0, 1.0, 0.0), Point3::new(1.0, 2.0, 36.5));
    assert!(meets(&steep), "one corner over the move");
    assert!(meets(&tri(4.0, 4.0, f64::NAN)), "a height that is not a number");
}

/// #7370: the open boundary counts as the only area control.
#[test]
fn only_open_is_the_open_boundary_and_nothing_else() {
    use crate::operation::{AreaControls, ChainSide, OpenBoundary};
    let open = AreaControls { open: Some(OpenBoundary { picks: Vec::new(), side: ChainSide::Inside }), ..Default::default() };
    assert!(open.only_open());
    assert!(!AreaControls::default().only_open());
    assert!(!AreaControls { extension: 1.0, ..open }.only_open());
}
