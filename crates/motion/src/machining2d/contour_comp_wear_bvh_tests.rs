//! Unit tests for `contour_comp_wear_bvh`: `OwnOpen` guards, `OwnWall` arc
//! forgiveness, `arc_aabb` cardinal extrema, `arc_seg_gap` exact distance,
//! `e.pad` in `clears_arc`, `from_open` collapsed corners, and `AtSeam` bounds (#9911).
//! Provenance: synthetic 2D geometry fixtures.

use super::*;
use crate::cl::MoveKind;
use crate::geo2d::Loop;
use crate::machining2d::contour_comp_wear_gap::{WallBound, wear_path_gap_limit};

fn feed(a: (f64, f64), b: (f64, f64)) -> Move {
    Move::new(MoveKind::Feed, Point3::new(a.0, a.1, -1.0), Point3::new(b.0, b.1, -1.0), Some(500.0))
}

#[test]
fn own_open_requires_both_growth_and_min_gap_floor() {
    // 1. Kills OwnOpen growth-by-d test off: opposing wall at Y = 0 (n = (0, +1));
    //    move at Y = 3.002 shifts toward it to Y = 3.000 (d = 0.002). gd = 3.000 >= min_gap (2.996),
    //    but gd < g0 + 0.85 * d - 1e-4 = 3.0036 -> must return false.
    let horiz = WallBvh::from_sided_walls(&[SidedWall {
        label: "h".into(),
        pts: vec![Point2::new(0.0, 0.0), Point2::new(10.0, 0.0)],
        error: 0.0,
    }], None);
    let skip_opp = SkipRule::OwnOpen {
        n: Point2::new(0.0, -1.0),
        orig: (Point2::new(2.0, 3.002), Point2::new(8.0, 3.002)),
        d: 0.002,
        min_gap: 2.996,
    };
    assert!(!horiz.clears_seg(Point2::new(2.0, 3.000), Point2::new(8.0, 3.000), skip_opp, 3.0019));

    // 2. Kills OwnOpen min_gap floor off: wall at X = 0 (n = (-1, 0)); move at X = 2.900
    //    (already 0.10 mm gouged) shifts +X by d = 0.500 to X = 3.400. gd = g0 + d passes
    //    growth-by-d, but gd = 3.400 < min_gap = 3.494 -> must return false; X = 2.995 passes.
    let vert = WallBvh::from_sided_walls(&[SidedWall {
        label: "v".into(),
        pts: vec![Point2::new(0.0, 0.0), Point2::new(0.0, 10.0)],
        error: 0.0,
    }], None);
    let skip_gouged = SkipRule::OwnOpen {
        n: Point2::new(1.0, 0.0),
        orig: (Point2::new(2.900, 2.0), Point2::new(2.900, 8.0)),
        d: 0.5,
        min_gap: 3.494,
    };
    assert!(!vert.clears_seg(Point2::new(3.400, 2.0), Point2::new(3.400, 8.0), skip_gouged, 3.4999));
    let skip_sag = SkipRule::OwnOpen {
        n: Point2::new(1.0, 0.0),
        orig: (Point2::new(2.995, 2.0), Point2::new(2.995, 8.0)),
        d: 0.5,
        min_gap: 3.494,
    };
    assert!(vert.clears_seg(Point2::new(3.495, 2.0), Point2::new(3.495, 8.0), skip_sag, 3.4999));
}

#[test]
fn arc_own_wall_corner_forgiveness_is_outward_only_and_slack_bounded() {
    // 1. Kills OwnWall corner forgiveness off: 120-deg open outward roll around (30, 30) with
    //    r = 2.998 + 0.5 = 3.498 < need = 3.4995 and far-end d_dot = -0.5 <= 0.5 -> must pass.
    let corner_bvh = WallBvh::from_sided_walls(&[SidedWall {
        label: "w1".into(),
        pts: vec![Point2::new(80.0, 30.0), Point2::new(30.0, 30.0)],
        error: 0.0,
    }], None);
    assert!(corner_bvh.clears_arc(
        Point2::new(30.0, 30.0), 3.498, -FRAC_PI_2, -1.0, 2.0 * PI / 3.0,
        ArcSkipRule::OwnWall { inward: false, inner_r: 0.006 }, 3.4995,
    ));

    // 2. Kills OwnWall forgiveness also inward: inward bore arc with pin inside inner_r
    //    and opposing normal (d_dot = -1 <= 0.5) must return false.
    let pin_bvh = WallBvh::from_sided_walls(&[SidedWall {
        label: "pin".into(),
        pts: vec![Point2::new(1.5, 0.2), Point2::new(1.5, 0.0)],
        error: 0.0,
    }], None);
    assert!(!pin_bvh.clears_arc(
        Point2::new(0.0, 0.0), 4.0, -0.5, 1.0, 1.0,
        ArcSkipRule::OwnWall { inward: true, inner_r: 2.006 }, 3.5,
    ));

    // 3. Kills inner_r applied to closed contours too: closed boss arc r_orig = 10.0 with
    //    an opposing wall 0.002 mm outside (dist = 10.002 <= 10.006) must bound limit near 0.
    let circle = |n: usize| {
        Loop::new((0..n).map(|i| {
            let a = TAU * (i as f64) / (n as f64);
            Point2::new(10.0 * a.cos(), 10.0 * a.sin())
        }).collect()).unwrap()
    };
    let blocker = Loop::new(vec![
        Point2::new(10.002, -2.0), Point2::new(15.0, -2.0),
        Point2::new(15.0, 2.0), Point2::new(10.002, 2.0),
    ]).unwrap();
    let closed_reg = Region::new(vec![circle(64), blocker]).unwrap();
    let prog_closed = [
        feed((0.0, 12.0), (0.0, 10.0)),
        feed((0.0, 10.0), (0.0, -10.0)).with_arc(Point2::new(0.0, 0.0), false),
        feed((0.0, -10.0), (0.0, -12.0)),
    ];
    let (lim_closed, _) = wear_path_gap_limit(
        &prog_closed, (false, false), true, 1.0,
        WallBound::Closed { center: &closed_reg, inside: false, tol: 0.005 },
    );
    assert!(lim_closed < 0.01, "closed boss must not skip opposing wall at +0.002 mm, got {lim_closed}");

    // 4. Kills inner_r slack 0.006 -> 0.5: open outward arc r_orig = 3.0 about (30, 30) with
    //    opposing wall at dist = 0.30 (<= 0.5, > 0.006) must fail wear_path_gap_limit.
    let walk_open = [feed((30.0, 27.0), (27.0, 30.0)).with_arc(Point2::new(30.0, 30.0), false)];
    let prog_open = [feed((32.0, 27.0), (30.0, 27.0)), walk_open[0], feed((27.0, 30.0), (27.0, 32.0))];
    let wall_pin = [Point2::new(29.8, 29.7), Point2::new(30.2, 29.7)];
    let (lim_open, _) = wear_path_gap_limit(
        &prog_open, (false, false), true, 1.0,
        WallBound::Open { wall: Some(&wall_pin), walk: &walk_open, r: 3.0, climb: true },
    );
    assert!(lim_open < 0.05, "open arc must not forgive opposing wall at dist 0.30 mm, got {lim_open}");
}

#[test]
fn arc_aabb_and_arc_seg_gap_and_pad_cover_every_geometric_case() {
    // 1. Kills arc_aabb no cardinal points across all 4 cardinals (0, 90, 180, 270 deg).
    for k in 0..4 {
        let ang = (k as f64) * FRAC_PI_2;
        let (cx, cy) = (10.05 * ang.cos(), 10.05 * ang.sin());
        let (tx, ty) = (-ang.sin() * 0.05, ang.cos() * 0.05);
        let bvh = WallBvh::from_sided_walls(&[SidedWall {
            label: "c".into(),
            pts: vec![Point2::new(cx - tx, cy - ty), Point2::new(cx + tx, cy + ty)],
            error: 0.0,
        }], None);
        assert!(
            !bvh.clears_arc(Point2::new(0.0, 0.0), 10.0, ang - 0.8, 1.0, 1.6, ArcSkipRule::None, 0.2),
            "cardinal {k} must not be pruned by arc_aabb"
        );
    }

    // 2. Kills arc_seg_gap: crossing test, arc end p1, centre foot, and both segment ends ea/eb.
    let (g_cross, _, _) = arc_seg_gap(
        Point2::new(0.0, 0.0), 5.0, 0.2, 1.0, 1.1, Point2::new(2.0, 2.0), Point2::new(6.0, 6.0),
    );
    assert!(g_cross < 1e-9, "crossing segment must report 0 gap, got {g_cross}");

    let (g_p1, _, _) = arc_seg_gap(
        Point2::new(0.0, 0.0), 5.0, 0.0, 1.0, FRAC_PI_2, Point2::new(-0.2, 5.1), Point2::new(-1.0, 5.1),
    );
    assert!((g_p1 - 0.2_f64.hypot(0.1)).abs() < 1e-9, "arc end p1 must win, got {g_p1}");

    let (g_foot, _, _) = arc_seg_gap(
        Point2::new(0.0, 0.0), 5.0, 0.0, 1.0, FRAC_PI_2, Point2::new(0.0, 7.2), Point2::new(7.2, 0.0),
    );
    assert!((g_foot - (3.6_f64.hypot(3.6) - 5.0)).abs() < 1e-9, "centre foot must win, got {g_foot}");

    let want_end = (5.0 - 4.8_f64.hypot(1.0)).abs();
    let (g_ea, _, _) = arc_seg_gap(
        Point2::new(0.0, 0.0), 5.0, 0.0, 1.0, FRAC_PI_2, Point2::new(4.8, 1.0), Point2::new(0.5, 0.5),
    );
    let (g_eb, _, _) = arc_seg_gap(
        Point2::new(0.0, 0.0), 5.0, 0.0, 1.0, FRAC_PI_2, Point2::new(0.5, 0.5), Point2::new(4.8, 1.0),
    );
    assert!((g_ea - want_end).abs() < 1e-9 && (g_eb - want_end).abs() < 1e-9, "seg ends: {g_ea} {g_eb}");

    // 3. Kills clears_arc e.pad dropped.
    let make_pad = |err: f64| WallBvh::from_sided_walls(&[SidedWall {
        label: "p".into(),
        pts: vec![Point2::new(-2.0, 5.4), Point2::new(2.0, 5.4)],
        error: err,
    }], None);
    assert!(make_pad(0.0).clears_arc(Point2::new(0.0, 0.0), 5.0, 1.0, 1.0, 1.1, ArcSkipRule::None, 0.30));
    assert!(!make_pad(0.25).clears_arc(Point2::new(0.0, 0.0), 5.0, 1.0, 1.0, 1.1, ArcSkipRule::None, 0.30));
}

#[test]
fn from_open_collapsed_corners_and_at_seam_6um_bound_hold() {
    // 1. Kills from_open collapsed arc dropped (single r_w == 0 outside corner arc).
    let lone_arc = [feed((30.0, 27.0), (27.0, 30.0)).with_arc(Point2::new(30.0, 30.0), false)];
    let bvh_arc = WallBvh::from_open(None, &lone_arc, 3.0, true);
    assert!(!bvh_arc.is_empty());
    assert!(!bvh_arc.clears_seg(Point2::new(30.0, 30.0), Point2::new(30.0, 30.0), SkipRule::None, 0.5));

    // 2. Kills from_open collapsed segment dropped (short outward-turning chord whose ta + tb >= len).
    let a = (0.0, 0.0);
    let b = (0.5, 0.0);
    let c = (0.5 + 5.0 * (PI / 3.0).cos(), 5.0 * (PI / 3.0).sin());
    let prev = (-5.0 * (PI / 3.0).cos(), 5.0 * (PI / 3.0).sin());
    let walk = [feed(prev, a), feed(a, b), feed(b, c)];
    let bvh_seg = WallBvh::from_open(None, &walk, 3.0, false);
    let mid = Point2::new(0.25, 3.0);
    assert!(!bvh_seg.clears_seg(mid, mid, SkipRule::None, 0.1));

    // 3. Kills AtSeam 0.97 -> 0.9999 and 0.9999 -> 0.97 / shortfall cap dropped:
    //    edge tilted 10 deg (dot = 0.9848) passes at d = 0.200 (shortfall 3.0 um <= 6 um)
    //    and fails at d = 0.600 (shortfall 9.1 um > 6 um).
    let t10 = 10.0_f64.to_radians();
    let tilt = WallBvh::from_sided_walls(&[SidedWall {
        label: "t".into(),
        pts: vec![Point2::new(0.0, 0.0), Point2::new(10.0 * t10.cos(), 10.0 * t10.sin())],
        error: 0.0,
    }], None);
    let seam = SkipRule::AtSeam { pt: Point2::new(0.0, 0.0), n: Point2::new(0.0, 1.0), tol: 0.02 };
    assert!(tilt.clears_seg(Point2::new(0.0, 2.0), Point2::new(0.0, 0.2), seam, 0.1999));
    assert!(!tilt.clears_seg(Point2::new(0.0, 2.0), Point2::new(0.0, 0.6), seam, 0.5999));
}
