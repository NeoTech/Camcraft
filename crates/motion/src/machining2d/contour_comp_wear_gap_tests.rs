//! Unit tests for `contour_comp_wear_gap`, `contour_comp_wear_bvh`, and
//! open-arc sag / mixed-Perpendicular true-up bounds (#9911).
//! Provenance: synthetic 2D geometry fixtures.

use super::*;
use crate::cl::{CompSpan, PathBuilder};
use crate::entry::Entry3D;
use crate::geo2d::Loop;
use crate::links::{Approach, Compensation, Links};
use crate::machining2d::{ContourParams, Lead, Side};

fn wide_square(half: f64) -> Region {
    Region::new(vec![Loop::new(vec![
        Point2::new(-half, -half),
        Point2::new(half, -half),
        Point2::new(half, half),
        Point2::new(-half, half),
    ]).unwrap()]).unwrap()
}

fn line(a: (f64, f64), b: (f64, f64)) -> Move {
    Move::new(MoveKind::Feed, Point3::new(a.0, a.1, -1.0), Point3::new(b.0, b.1, -1.0), Some(500.0))
}

fn wear_open_params(diam: f64, radius: f64, ext: f64) -> ContourParams {
    ContourParams {
        tool_diameter: diam,
        stock_to_leave: 0.0,
        clearance_z: 5.0,
        retract_z: 2.0,
        top_z: 0.0,
        bottom_z: -2.0,
        stepdown: 2.0,
        feed: 500.0,
        plunge_feed: 100.0,
        climb: true,
        side: Side::Auto,
        lead: Lead::Arc { radius },
        tolerance: 0.01,
        tab_count: 0,
        tab_width: 0.0,
        tab_height: 0.0,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        blend_turns: false,
        blend_radius: None,
        links: Links {
            approach: Approach { compensation: Compensation::Wear, ext_in: ext, ext_out: ext, ..Approach::DEFAULT },
            ..Links::PLANAR
        },
        picks: Default::default(),
        stock_footprint: None,
        stock_solid: None,
    }
}

#[test]
fn inward_and_outward_corner_steps_bound_wear_path_gap_limit() {
    let air = wide_square(50.0);
    let bound = WallBound::Closed { center: &air, inside: true, tol: 0.005 };
    let inward = [
        line((-10.0, -2.0), (-10.0, 0.0)),
        line((-10.0, 0.0), (0.0, 0.0)),
        line((0.0, 0.0), (0.0, 0.40)),
        line((0.0, 0.40), (-10.0, 0.40)),
        line((-10.0, 0.40), (-10.0, 2.40)),
    ];
    let lim_in = wear_path_gap_limit(&inward, (false, false), true, 1.0, bound).0;
    assert!((0.198..=0.202).contains(&lim_in), "inward 0.40 mm step must bound limit to 0.200 mm, got {lim_in}");

    let bound_out = WallBound::Closed { center: &air, inside: true, tol: 0.005 };
    let outward = [
        line((-10.0, 2.0), (-10.0, 0.0)),
        line((-10.0, 0.0), (0.0, 0.0)),
        line((0.0, 0.0), (0.0, -0.40)),
        line((0.0, -0.40), (-10.0, -0.40)),
        line((-10.0, -0.40), (-10.0, -2.40)),
    ];
    let lim_out = wear_path_gap_limit(&outward, (false, false), true, 1.0, bound_out).0;
    assert!((0.198..=0.202).contains(&lim_out), "outward 0.40 mm step must bound limit to 0.200 mm, got {lim_out}");
}

#[test]
fn bvh_wear_limit_scales_on_dense_outline_and_finds_exact_gap() {
    let circle_loop = |cx: f64, n: usize| {
        let pts = (0..n)
            .map(|i| {
                let a = TAU * (i as f64) / (n as f64);
                Point2::new(cx + 20.0 * a.cos(), 20.0 * a.sin())
            })
            .collect();
        Loop::new(pts).unwrap()
    };
    let center = Region::new(vec![circle_loop(0.0, 1000), circle_loop(40.5, 1000)]).unwrap();
    let n = 1000usize;
    let pt = |i: usize| {
        let a = PI - TAU * (i as f64) / (n as f64);
        (20.0 * a.cos(), 20.0 * a.sin())
    };
    let mut prog = Vec::with_capacity(n + 2);
    prog.push(line((-23.0, 0.0), pt(0)));
    for i in 0..n {
        prog.push(line(pt(i), pt(i + 1)));
    }
    prog.push(line(pt(n), (-23.0, 0.0)));
    let lim = wear_path_gap_limit(
        &prog,
        (false, false),
        true,
        1.0,
        WallBound::Closed { center: &center, inside: false, tol: 0.002 },
    ).0;
    assert!((0.245..=0.255).contains(&lim), "2000-edge BVH must find 0.250 mm gap, got {lim}");
}

#[test]
fn bvh_pruning_mask_seam_distance_wall_pad_and_uncomp_cross_chain_tightening() {
    // 1. Kills bvh.rs:89 (opposing_mask 0.80 -> -0.5): edge normal (0, +1) is 90 deg
    //    and 105 deg from query normal; both octants must stay unpruned and report false.
    let wall = SidedWall {
        label: "w".into(),
        pts: vec![Point2::new(0.0, 0.0), Point2::new(10.0, 0.0)],
        error: 0.0,
    };
    let bvh = WallBvh::from_sided_walls(&[wall], None);
    for qn in [Point2::new(1.0, 0.0), Point2::new(0.966, -0.259)] {
        assert!(
            !bvh.clears_seg(Point2::new(2.0, 0.2), Point2::new(8.0, 0.2), SkipRule::SameNormal(qn), 0.5),
            "opposing_mask must not prune edge at normal {qn:?}"
        );
    }

    // 2. Kills bvh.rs:222 (AtSeam without distance check): edge at Y = 0 matches normal (0, +1),
    //    so pt = (5, 0) skips it while pt = (5, 2.0) (2 mm away) must NOT skip it.
    let at_seam = SkipRule::AtSeam { pt: Point2::new(5.0, 0.0), n: Point2::new(0.0, 1.0), tol: 0.02 };
    let far_seam = SkipRule::AtSeam { pt: Point2::new(5.0, 2.0), n: Point2::new(0.0, 1.0), tol: 0.02 };
    assert!(bvh.clears_seg(Point2::new(5.0, 0.1), Point2::new(5.0, 2.0), at_seam, 0.5));
    assert!(!bvh.clears_seg(Point2::new(5.0, 0.1), Point2::new(5.0, 2.0), far_seam, 0.5));

    // 3. Kills bvh.rs:228 (wall pad ignored): wall at Y = 3.30 with error = 0.15 mm beside a
    //    distance = 3.0 path along Y = 0 -> 2*d <= 0.15 => d <= 0.075 (note ~0.072, not ~0.147).
    let other_pad = SidedWall {
        label: "other".into(),
        pts: vec![Point2::new(0.0, 3.30), Point2::new(20.0, 3.30)],
        error: 0.15,
    };
    let mut b = PathBuilder::new(Point3::new(0.0, 0.0, 5.0));
    b.push(MoveKind::Plunge, Point3::new(0.0, 0.0, -1.0), Some(100.0));
    let first = b.moves_len();
    b.push(MoveKind::Feed, Point3::new(2.0, 0.0, -1.0), Some(500.0));
    b.push(MoveKind::Feed, Point3::new(18.0, 0.0, -1.0), Some(500.0));
    b.push(MoveKind::Feed, Point3::new(20.0, 0.0, -1.0), Some(500.0));
    let last = b.moves_len() - 1;
    let prog = b.moves()[first..=last].to_vec();
    b.push_comp(CompSpan { side: CompSide::Left, radius: 3.0, wear: true, first, last, programmed: prog });
    let mut tp = b.finish();
    note_wear_limit(&mut tp.notes, Some(0.500));
    tighten_wear_limit_against_walls(&mut tp, &[other_pad], Some("self"), 3.0, 0.0);
    let lim_pad = parse_wear_limit_note(&tp.notes).expect("wear note");
    assert!((0.068..=0.076).contains(&lim_pad), "wall error pad (0.15 mm) must bound limit to ~0.072 mm, got {lim_pad}");

    // 4. Kills gap.rs:321 (cross-chain tightening skips moves without compensation):
    //    compensated span stands far away at Y = -20 while an uncompensated feed move at Y = 0
    //    stands 3.30 mm from other_wall (distance = 3.0 -> d <= 0.300, note ~0.297, not 0.997).
    let other_plain = SidedWall {
        label: "other".into(),
        pts: vec![Point2::new(0.0, 3.30), Point2::new(20.0, 3.30)],
        error: 0.0,
    };
    let mut b2 = PathBuilder::new(Point3::new(0.0, -20.0, 5.0));
    b2.push(MoveKind::Plunge, Point3::new(0.0, -20.0, -1.0), Some(100.0));
    let f2 = b2.moves_len();
    b2.push(MoveKind::Feed, Point3::new(2.0, -20.0, -1.0), Some(500.0));
    b2.push(MoveKind::Feed, Point3::new(10.0, -20.0, -1.0), Some(500.0));
    b2.push(MoveKind::Feed, Point3::new(12.0, -20.0, -1.0), Some(500.0));
    let l2 = b2.moves_len() - 1;
    let prog2 = b2.moves()[f2..=l2].to_vec();
    b2.push_comp(CompSpan { side: CompSide::Left, radius: 3.0, wear: true, first: f2, last: l2, programmed: prog2 });
    b2.push(MoveKind::Feed, Point3::new(12.0, 0.0, -1.0), Some(500.0));
    b2.push(MoveKind::Feed, Point3::new(18.0, 0.0, -1.0), Some(500.0));
    let mut tp2 = b2.finish();
    note_wear_limit(&mut tp2.notes, Some(1.000));
    tighten_wear_limit_against_walls(&mut tp2, &[other_plain], Some("self"), 3.0, 0.0);
    let lim_u = parse_wear_limit_note(&tp2.notes).expect("wear note");
    assert!((0.290..=0.302).contains(&lim_u), "uncompensated move must tighten limit to ~0.297 mm, got {lim_u}");
}

#[test]
fn open_outside_corner_arc_has_zero_chord_sag_in_bvh() {
    // SHOULD-FIX 1: 90-degree outside corner roll of radius 3.0 around (30, 30) with R = 3.0
    // tool at wear +1.0 (offset radius 4.0) keeps exact distance 4.0 from both walls -> limit 1.0.
    let walk = [
        line((27.0, 60.0), (27.0, 30.0)),
        line((27.0, 30.0), (30.0, 27.0)).with_arc(Point2::new(30.0, 30.0), true),
        line((30.0, 27.0), (80.0, 27.0)),
    ];
    let mut prog = vec![line((25.0, 60.0), (27.0, 60.0))];
    prog.extend_from_slice(&walk);
    prog.push(line((80.0, 27.0), (80.0, 25.0)));
    let lim = wear_path_gap_limit(
        &prog,
        (false, false),
        false,
        1.0,
        WallBound::Open { wall: None, walk: &walk, r: 3.0, climb: false },
    ).0;
    assert!((0.995..=1.000).contains(&lim), "exact arc check must hold 1.000 mm on 90 deg outside roll, got {lim}");

    // Same 90-degree outside corner tessellated as 14 inscribed 5 um chords (tol <= 0.005)
    // must ALSO hold 1.000 mm with both wall = None and wall = Some(exact), while an opposing
    // wall 3.200 mm off the straight leg still tightens the limit to 0.100 mm.
    let mut pts = vec![(80.0, 27.0), (30.0, 27.0)];
    for i in 1..14 {
        let a = -std::f64::consts::FRAC_PI_2 - std::f64::consts::FRAC_PI_2 * (i as f64 / 14.0);
        pts.push((30.0 + 3.0 * a.cos(), 30.0 + 3.0 * a.sin()));
    }
    pts.extend([(27.0, 30.0), (27.0, 60.0)]);
    let chord_walk: Vec<Move> = pts.windows(2).map(|w| line(w[0], w[1])).collect();
    let mut chord_prog = vec![line((80.0, 25.0), (80.0, 27.0))];
    chord_prog.extend_from_slice(&chord_walk);
    chord_prog.push(line((27.0, 60.0), (25.0, 60.0)));
    let lim_none = wear_path_gap_limit(
        &chord_prog, (false, false), true, 1.0,
        WallBound::Open { wall: None, walk: &chord_walk, r: 3.0, climb: true },
    ).0;
    assert!((0.995..=1.000).contains(&lim_none), "14-chord outside roll (wall=None) must hold 1.000 mm, got {lim_none}");
    let exact_wall = [Point2::new(80.0, 30.0), Point2::new(30.0, 30.0), Point2::new(30.0, 60.0)];
    let lim_some = wear_path_gap_limit(
        &chord_prog, (false, false), true, 1.0,
        WallBound::Open { wall: Some(&exact_wall), walk: &chord_walk, r: 3.0, climb: true },
    ).0;
    assert!((0.995..=1.000).contains(&lim_some), "14-chord outside roll (wall=Some) must hold 1.000 mm, got {lim_some}");
    // Opposing wall at Y = 23.80 (X 35..70, clear of G41 at X 80 -> 3.20 mm below Y = 27.0 -> limit 0.100 mm).
    let tight_wall = [
        Point2::new(35.0, 23.8), Point2::new(70.0, 23.8), Point2::new(70.0, 15.0),
        Point2::new(95.0, 15.0), Point2::new(95.0, 30.0), Point2::new(30.0, 30.0), Point2::new(30.0, 60.0),
    ];
    let lim_opp = wear_path_gap_limit(
        &chord_prog, (false, false), true, 1.0,
        WallBound::Open { wall: Some(&tight_wall), walk: &chord_walk, r: 3.0, climb: true },
    ).0;
    assert!((0.095..=0.105).contains(&lim_opp), "OwnOpen must still catch opposing wall at 0.100 mm, got {lim_opp}");
}

#[test]
fn need_lead_1e4_open_seam_pt_and_contour_open_run_wear_wall() {
    // 1. Kills need_lead 1e-4 -> 5e-4: wall 0.0003 mm short of d = 0.200 at G41 end fails.
    let wall_bvh = WallBvh::from_sided_walls(&[SidedWall {
        label: "w".into(),
        pts: vec![Point2::new(10.0, 0.0), Point2::new(0.0, 0.0)],
        error: 0.0,
    }], None);
    let prog_short = [line((5.0, 2.0), (5.0, -0.0003)), line((5.0, -0.0003), (8.0, -0.0003)), line((8.0, -0.0003), (8.0, 2.0))];
    assert!(!lead_straight_clears(&prog_short, false, false, true, &wall_bvh, 0.0, None, 0.200));

    // 2. Kills seam_pt not moved to the open wall: 72-chord open bore (r_wall = 5.0, r_tool = 3.0,
    //    r_c = 2.0) starting on chord vertex (2.0, 0.0) needs seam_pt shifted to (5.0, 0.0) so AtSeam
    //    forgives the 2.5 deg chord tilt (shortfall 3.2 um <= 6 um) and keeps ~0.400 mm instead of 0.000.
    let open_wall: Vec<Point2> = (0..=36).map(|k| {
        let a = PI * (k as f64) / 36.0;
        Point2::new(5.0 * a.cos(), 5.0 * a.sin())
    }).collect();
    let open_walk = [line((2.0, 0.0), (-2.0, 0.0)).with_arc(Point2::new(0.0, 0.0), true)];
    let open_prog = [line((0.0, 0.0), (2.0, 0.0)), open_walk[0], line((-2.0, 0.0), (0.0, 0.0))];
    let (lim_seam, _) = wear_path_gap_limit(
        &open_prog, (false, false), true, 0.4,
        WallBound::Open { wall: Some(&open_wall), walk: &open_walk, r: 3.0, climb: true },
    );
    assert!((0.390..=0.400).contains(&lim_seam), "open seam_pt must map onto wall, got {lim_seam}");

    // 3. Kills contour_run_side.rs:92 (motion no wall under Wear): 120-deg acute outside corner
    //    at tol = 0.005 drops to 0.000 without exact wall and keeps ~0.997 mm with it.
    let part = Region::new(vec![Loop::new(vec![
        Point2::new(30.0, 60.0), Point2::new(30.0, 30.0), Point2::new(55.98, 45.0), Point2::new(55.98, 60.0),
    ]).unwrap()]).unwrap();
    let mut p = wear_open_params(6.0, 1.0, 1.0);
    p.tolerance = 0.005;
    let run = [Point2::new(30.0, 60.0), Point2::new(30.0, 30.0), Point2::new(55.98, 45.0)];
    let tp = super::super::contour_open_run(&run, &p, &|_| Ok(Some(part.clone()))).expect("open run");
    let lim_run = parse_wear_limit_note(&tp.notes).expect("wear note");
    assert!((0.990..=1.000).contains(&lim_run), "contour_open_run 120-deg outside corner must keep ~0.997 mm, got {lim_run}");

    // 4. Pin exact arc_corner_trim on both inward (including None past reversal) and outward arcs.
    let ang = 22.5_f64.to_radians();
    let dt_in = arc_corner_trim(1.0, 0.5, true, ang, 0.5).expect("inward trim");
    assert!((dt_in.to_degrees() - 9.53).abs() < 0.05, "inward trim {dt_in}");
    assert!(arc_corner_trim(1.0, 0.02, true, ang, 0.98).is_none(), "past reversal must return None");
    let dt_out = arc_corner_trim(3.0, 3.3, false, 25.84_f64.to_radians(), 0.3).expect("outward trim");
    assert!((dt_out.to_degrees() - 1.22).abs() < 0.05, "outward trim {dt_out}");
}

#[test]
fn open_uncomp_xy_arc_subtracts_sag_and_true_up_wear_keeps_perp_end_allowance() {
    // 1. Kills contour_comp_wear_clear.rs:305 (open XY arc sag = 0.001 mm):
    //    straight open wall Y = 0 (walk at Y = 3.0, r = 3.0); uncompensated XY quarter-arc
    //    in lead_at..first approaches Y = 3.2505 -> stand 0.2505 - 0.001 = 0.2495 < 0.250 (refuses),
    //    while Y = 3.2525 (0.2515 >= 0.250) passes.
    let p_open = wear_open_params(6.0, 0.4, 0.3);
    let run_sag = |y_min: f64| {
        let z = -1.0;
        let mut b = PathBuilder::new(Point3::new(3.0, y_min + 2.0, 5.0));
        b.push(MoveKind::Plunge, Point3::new(3.0, y_min + 2.0, z), Some(100.0));
        let lead_at = b.moves_len();
        b.push_arc(MoveKind::Feed, Point3::new(5.0, y_min, z), Some(500.0), Point2::new(5.0, y_min + 2.0), true);
        b.push(MoveKind::Feed, Point3::new(-0.4, 3.7, z), Some(500.0));
        let first = b.moves_len();
        b.push(MoveKind::Feed, Point3::new(-0.4, 3.4, z), Some(500.0));
        b.push_arc(MoveKind::Feed, Point3::new(0.0, 3.0, z), Some(500.0), Point2::new(0.0, 3.4), true);
        let walk_at = b.moves_len();
        b.push(MoveKind::Feed, Point3::new(20.0, 3.0, z), Some(500.0));
        let out_at = b.moves_len();
        b.push_arc(MoveKind::Feed, Point3::new(20.4, 3.4, z), Some(500.0), Point2::new(20.0, 3.4), true);
        b.push(MoveKind::Feed, Point3::new(20.4, 3.7, z), Some(500.0));
        let out_end = b.moves_len();
        let mut lim = None;
        super::super::contour_comp_wear_clear::check_open_wear_short_span(
            b.moves(), &p_open, None, lead_at, first, walk_at, out_at, out_end - 1, out_end,
            (true, true), (0.25, 0.25), &mut lim,
        )
    };
    let err = run_sag(3.2505).unwrap_err().to_string();
    assert!(err.contains("wall clearance on the uncompensated move before G41/G42"), "{err}");
    assert!(run_sag(3.2525).is_ok());

    // 2. Kills contour_comp_wear.rs:343 (mixed Perpendicular end allowance in true_up_wear):
    //    a 3.7 um stub inside R = 6.2 before a 6.000 mm radial G40 straight moves G40.from
    //    0.003 mm outward (shrinking G40 to 5.997 mm >= 6.0 - 0.0151) when cleaned.
    let raw = [
        line((23.0, -10.2), (23.0, -9.2)),
        line((23.0, -9.2), (20.0, -6.2)).with_arc(Point2::new(20.0, -9.2), true),
        line((20.0, -6.2), (0.0, -6.2)),
        line((0.0, -6.2), (-6.1999996, -0.002164)).with_arc(Point2::new(0.0, 0.0), false),
        line((-6.1999996, -0.002164), (-6.197, 0.0)),
        line((-6.197, 0.0), (-12.197, 0.0)),
    ];
    let out = super::super::contour_comp_wear::true_up_wear(&raw, 0.01, (true, false), (0.25, 6.0), 0.25);
    assert_eq!(out.len(), raw.len() - 1, "mixed Perpendicular end allowance must accept cleaned 5.997 mm G40");
}
