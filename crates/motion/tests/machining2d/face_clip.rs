//! #10405: rotated and non-rectangular Face scanlines clip to the actual region
//! polygon (expanded by tool radius for full coverage and clean entry/exit)
//! instead of sweeping the unclipped rotated AABB.
//! Gate map (#10405): covers motion::machining2d (face, face_rows, face_raster, face_holes, face_keep, face_flat).
//! Provenance: our own geometry tests over the Face generator; no vendor material consulted.

use camcraft_motion::cl::MoveKind;
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::machining2d::{FaceHoles, FaceParams, face, face_picked};
use camcraft_motion::path_picks::{PathPick, PathPicks};

fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Region {
    Region::new(vec![
        Loop::new(vec![
            Point2::new(x0, y0),
            Point2::new(x1, y0),
            Point2::new(x1, y1),
            Point2::new(x0, y1),
        ])
        .expect("loop"),
    ])
    .expect("region")
}

fn dist_pt_seg(p: Point2, a: Point2, b: Point2) -> f64 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let l2 = dx * dx + dy * dy;
    if l2 <= 1e-18 {
        return (p.x - a.x).hypot(p.y - a.y);
    }
    let t = (((p.x - a.x) * dx + (p.y - a.y) * dy) / l2).clamp(0.0, 1.0);
    (p.x - (a.x + t * dx)).hypot(p.y - (a.y + t * dy))
}

fn dist_pt_rect(p: Point2, x0: f64, y0: f64, x1: f64, y1: f64) -> f64 {
    let dx = (x0 - p.x).max(0.0).max(p.x - x1);
    let dy = (y0 - p.y).max(0.0).max(p.y - y1);
    dx.hypot(dy)
}

fn base(d: f64, stepover: f64) -> FaceParams {
    FaceParams {
        tool_diameter: d,
        edge_over: [0.0; 2],
        stepover,
        clearance_z: 15.0,
        cut_z: 0.0,
        top_z: None,
        stepdown: None,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        one_way: false,
        direction_angle: 0.0,
        stepover_overrun: 0.0,
        blend_turns: false,
        blend_radius: None,
        holes: FaceHoles::Lift,
        stock_top: None,
    }
}

/// Real-world #10405 shop reproduction: 63.5 x 101.6 mm stock, D=6.35 mm,
/// stepover=3.5 mm, direction_angle=45 deg (both one_way and serpentine).
/// Unclipped AABB previously swept X[-51.1, 114.6], Y[-32.0, 133.6] (~4500 mm
/// of cutting moves). Clipped scanlines stay tight to the stock envelope, keep
/// 100% surface coverage, and keep every plunge outside the stock.
#[test]
fn rotated_45_face_clips_tight_to_stock_with_full_coverage_and_air_plunges() {
    let (w, h, d) = (63.5, 101.6, 6.35);
    let r = d * 0.5;
    let region = rect(0.0, 0.0, w, h);

    for one_way in [true, false] {
        let p = FaceParams { one_way, direction_angle: 45.0, ..base(d, 3.5) };
        let path = face(&region, &p).expect("45 deg clipped face");
        let feeds: Vec<_> = path.moves.iter().filter(|m| m.kind == MoveKind::Feed).collect();
        assert!(feeds.len() >= 20, "one_way={one_way}: expected multiple rows");

        // Tight XY envelope: every feed/plunge point stays within ~2.5*r of the stock box
        // (far inside the old unclipped X[-51.1, 114.6] Y[-32.0, 133.6]).
        let pad = 2.5 * r;
        let mut cut_len = 0.0;
        for m in &path.moves {
            if matches!(m.kind, MoveKind::Feed | MoveKind::Plunge) {
                for pt in [m.from, m.to] {
                    assert!(
                        pt.x >= -pad && pt.x <= w + pad && pt.y >= -pad && pt.y <= h + pad,
                        "one_way={one_way}: move point ({:.2}, {:.2}) left tight stock envelope",
                        pt.x,
                        pt.y
                    );
                }
            }
            if m.kind == MoveKind::Feed {
                cut_len += (m.to.x - m.from.x).hypot(m.to.y - m.from.y);
            }
            if m.kind == MoveKind::Plunge {
                let d_stock = dist_pt_rect(Point2::new(m.to.x, m.to.y), 0.0, 0.0, w, h);
                assert!(
                    d_stock >= r - 1e-6,
                    "one_way={one_way}: plunge ({:.3}, {:.3}) enters stock (dist {d_stock:.3} < r {r:.3})",
                    m.to.x,
                    m.to.y
                );
            }
        }
        // Theoretical swept area / stepover is ~1843 mm; clipped path with entry/exit
        // stays well below 2800 mm (unclipped AABB was >4100 mm).
        assert!(cut_len < 2800.0, "one_way={one_way}: clipped feed length too long ({cut_len:.1} mm)");

        // Dense coverage check: every sample on [0, w] x [0, h] is within tool radius r of a Feed.
        let mut x = 0.0;
        while x <= w + 1e-9 {
            let mut y = 0.0;
            while y <= h + 1e-9 {
                let q = Point2::new(x.min(w), y.min(h));
                let covered = feeds.iter().any(|m| {
                    dist_pt_seg(q, Point2::new(m.from.x, m.from.y), Point2::new(m.to.x, m.to.y)) <= r + 1e-6
                });
                assert!(covered, "one_way={one_way}: point ({:.2}, {:.2}) left unfaced", q.x, q.y);
                y += 2.0;
            }
            x += 2.0;
        }
    }
}

#[test]
fn clipped_scanlines_handle_circle_blend_turns_overrun_picks_and_holes() {
    // 1. Circle (R=25) at 0 deg: outer rows shorten vs center rows and stay tight to circle.
    let r_circle = 25.0;
    let circle_pts: Vec<Point2> = (0..64)
        .map(|i| {
            let a = (i as f64) * std::f64::consts::TAU / 64.0;
            Point2::new(r_circle * a.cos(), r_circle * a.sin())
        })
        .collect();
    let circle = Region::new(vec![Loop::new(circle_pts).expect("loop")]).expect("circle");
    let path_c = face(&circle, &FaceParams { one_way: true, ..base(6.0, 4.0) }).expect("circle face");
    let lens: Vec<f64> = path_c
        .moves
        .iter()
        .filter(|m| m.kind == MoveKind::Feed)
        .map(|m| (m.to.x - m.from.x).hypot(m.to.y - m.from.y))
        .collect();
    let min_len = lens.iter().copied().fold(f64::INFINITY, f64::min);
    let max_len = lens.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    // At y = 25 - 3 = 22, strip [19, 25] has chord 2*sqrt(25^2 - 19^2) ≈ 32.5 + 2*3 = 38.5 vs 56.0.
    assert!(min_len < max_len * 0.75, "outer circle rows must be much shorter than diameter: min={min_len:.1} max={max_len:.1}");

    // 2. Blended turns at 45 deg keep valid circular arcs AND clip far tighter than the AABB.
    let stock = rect(0.0, 0.0, 60.0, 100.0);
    let path_b = face(&stock, &FaceParams { blend_turns: true, direction_angle: 45.0, ..base(6.0, 4.0) })
        .expect("45 deg blended face");
    let arcs: Vec<_> = path_b.moves.iter().filter(|m| m.arc.is_some()).collect();
    assert!(!arcs.is_empty(), "expected blended semicircle arcs at 45 deg");
    for m in &arcs {
        let c = m.arc.expect("arc").center;
        let r0 = (m.from.x - c.x).hypot(m.from.y - c.y);
        let r1 = (m.to.x - c.x).hypot(m.to.y - c.y);
        assert!((r0 - r1).abs() < 2e-3, "arc radii mismatch: r0={r0} r1={r1}");
    }
    let max_x = path_b.moves.iter().map(|m| m.to.x).fold(f64::NEG_INFINITY, f64::max);
    assert!(max_x < 75.0, "blended 45 deg face must stay tight to stock X<=60 (got max_x={max_x:.1})");

    // 3. stepover_overrun > r at 45 deg keeps outer overrun rows tight to corners (not full AABB).
    let path_ov = face(&stock, &FaceParams { one_way: true, direction_angle: 45.0, stepover_overrun: 8.0, ..base(6.0, 4.0) })
        .expect("45 deg overrun face");
    let max_x_ov = path_ov
        .moves
        .iter()
        .filter(|m| m.kind == MoveKind::Feed)
        .map(|m| m.from.x.max(m.to.x))
        .fold(f64::NEG_INFINITY, f64::max);
    assert!(max_x_ov < 80.0, "45 deg overrun must stay near stock corners (got max_x={max_x_ov:.1})");

    // 4. Start pick on a 45 deg rotated rectangle succeeds (Raster::held checks row endpoints).
    let pk = PathPicks { start: vec![PathPick::xy(Point2::new(60.0, 0.0))], exit: Vec::new(), tabs: Vec::new() };
    let path_pk = face_picked(&stock, &FaceParams { direction_angle: 45.0, ..base(6.0, 4.0) }, 0.0, None, None, &pk)
        .expect("45 deg start pick");
    assert!(path_pk.moves.iter().any(|m| m.kind == MoveKind::Feed));

    // 5. Axis-aligned 0 deg rectangle keeps exact [lo.x - r, hi.x + r] endpoints.
    let path_0 = face(&stock, &base(6.0, 4.0)).expect("0 deg rect");
    for m in path_0.moves.iter().filter(|m| m.kind == MoveKind::Feed && (m.from.y - m.to.y).abs() < 1e-9) {
        assert!((m.from.x.min(m.to.x) - (-3.0)).abs() < 1e-9 && (m.from.x.max(m.to.x) - 63.0).abs() < 1e-9);
    }
}
