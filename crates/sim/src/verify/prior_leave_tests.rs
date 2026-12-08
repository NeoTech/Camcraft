//! #5680: the skin law's geometry and its conviction, on the issue's tower.

use super::*;
use crate::cl::ArcMove;
use crate::geo2d::Point2;

fn tri(a: [f64; 3], b: [f64; 3], c: [f64; 3]) -> Triangle {
    Triangle::new(Point3::new(a[0], a[1], a[2]), Point3::new(b[0], b[1], b[2]), Point3::new(c[0], c[1], c[2]))
}

/// The issue's part: a base top at Z15 and a 60 x 40 tower to Z75.
fn tower() -> Vec<Triangle> {
    let (x0, x1, y0, y1, z0, z1) = (-30.0, 30.0, -20.0, 20.0, 15.0, 75.0);
    let quad = |a: [f64; 3], b: [f64; 3], c: [f64; 3], d: [f64; 3]| [tri(a, b, c), tri(a, c, d)];
    let mut f = Vec::new();
    f.extend(quad([-80.0, -80.0, z0], [80.0, -80.0, z0], [80.0, 80.0, z0], [-80.0, 80.0, z0]));
    f.extend(quad([x0, y0, z1], [x1, y0, z1], [x1, y1, z1], [x0, y1, z1]));
    f.extend(quad([x0, y0, z0], [x1, y0, z0], [x1, y0, z1], [x0, y0, z1]));
    f.extend(quad([x1, y0, z0], [x1, y1, z0], [x1, y1, z1], [x1, y0, z1]));
    f.extend(quad([x1, y1, z0], [x0, y1, z0], [x0, y1, z1], [x1, y1, z1]));
    f.extend(quad([x0, y1, z0], [x0, y0, z0], [x0, y0, z1], [x0, y1, z1]));
    f
}

fn rapid(from: [f64; 3], to: [f64; 3]) -> Move {
    Move::new(MoveKind::Rapid, Point3::new(from[0], from[1], from[2]), Point3::new(to[0], to[1], to[2]), None)
}

fn feed(from: [f64; 3], to: [f64; 3]) -> Move {
    Move::new(MoveKind::Feed, Point3::new(from[0], from[1], from[2]), Point3::new(to[0], to[1], to[2]), Some(3600.0))
}

/// A ring pass along the wall at X-55 (axis 25 from it) at `z`, ending at (-55, 0).
fn pass(z: f64) -> Move {
    feed([-55.0, -40.0, z], [-55.0, 0.0, z])
}

fn lift() -> Move {
    rapid([-55.0, 0.0, 15.001], [-55.0, 0.0, 100.0])
}

fn law(prior: f64) -> LeaveLaw {
    match LeaveLaw::of(25.0, prior, 0.0, 14.0, 0.0) {
        Some(l) => l,
        None => panic!("the skin law stands for a leave of {prior} ahead"),
    }
}

#[test]
fn the_disc_reads_the_wall_it_reaches_and_not_the_one_it_misses() {
    let f = tower();
    // The issue's axis, 25.000 from the wall at X-30: a disc of 25.3 reaches it.
    assert_eq!(part_top_in_disc(&f, -55.0, 0.0, 25.3), Some(75.0));
    // 25.4 from the wall: only the base.
    assert_eq!(part_top_in_disc(&f, -55.4, 0.0, 25.3), Some(15.0));
    // Off the part entirely.
    assert_eq!(part_top_in_disc(&f, -200.0, 0.0, 25.3), None);
}

#[test]
fn a_sloped_facet_peaks_up_its_slope_on_the_circle() {
    // z = x over a large facet: the disc about (0, 0) of radius 2 peaks at x = 2.
    let f = [tri([-50.0, -50.0, -50.0], [50.0, -50.0, 50.0], [0.0, 50.0, 0.0])];
    let top = part_top_in_disc(&f, 0.0, 0.0, 2.0).unwrap_or(f64::NAN);
    assert!((top - 2.0).abs() < 1e-9, "{top}");
}

#[test]
fn the_law_stands_only_when_a_thicker_skin_is_ahead() {
    assert!(LeaveLaw::of(25.0, 0.3, 0.0, 14.0, 0.0).is_some());
    assert!(LeaveLaw::of(25.0, 0.3, 0.3, 14.0, 0.0).is_none());
    assert!(LeaveLaw::of(25.0, 0.0, 0.0, 14.0, 0.0).is_none());
    assert!(LeaveLaw::of(f64::NAN, 0.3, 0.0, 14.0, 0.0).is_none());
}

#[test]
fn the_issue_lift_runs_through_the_skin_and_one_above_it_does_not() {
    let f = tower();
    let l = law(0.3);
    // One level at Z15.001: its flutes clear the skin to Z29.001, the skin stands to Z75.3.
    let moves = [pass(15.001), lift()];
    assert_eq!(l.skin_top(&f, &moves, 1), Some(75.3));
    let above = [pass(15.001), rapid([-55.0, 0.0, 76.3], [-55.0, 0.0, 100.0])];
    assert_eq!(l.skin_top(&f, &above, 1), None);
    // Beside the wall, but with no skin: the op keeps the leave ahead.
    let off = [feed([-55.31, -40.0, 15.001], [-55.31, 0.0, 15.001]), rapid([-55.31, 0.0, 15.001], [-55.31, 0.0, 100.0])];
    assert_eq!(l.skin_top(&f, &off, 1), None);
    // Out in the open, after a pass there: only the floor's skin, which the pass cleared.
    let open = [feed([-100.0, -40.0, 15.001], [-100.0, 0.0, 15.001]), rapid([-100.0, 0.0, 15.001], [-100.0, 0.0, 100.0])];
    assert_eq!(l.skin_top(&f, &open, 1), None);
    // Where nothing of the op cut, the floor's skin stands too.
    let floor = l.skin_top(&f, &open[1..], 0);
    assert!(floor.is_some_and(|t| (t - 15.3).abs() < 1e-9), "{floor:?}");
    // A feed is not judged.
    assert_eq!(l.skin_top(&f, &moves, 0), None);
}

#[test]
fn levels_that_rode_the_wall_without_a_gap_cleared_the_skin() {
    let f = tower();
    let l = law(2.0);
    // Stepdown 6 under 14 mm flutes from Z75 down: every band joins the next.
    let mut moves: Vec<Move> = (0..11).map(|k| pass(75.0 - 6.0 * f64::from(k))).collect();
    moves.push(pass(15.001));
    moves.push(lift());
    assert_eq!(l.skin_top(&f, &moves, moves.len() - 1), None);
}

#[test]
fn a_top_above_the_wall_with_skipped_levels_still_meets_the_skin() {
    // The pre-review's case: a Top above the tower, but only the levels at
    // Z75 and Z15.001 rode the wall (the rest mask skipped the others).
    let f = tower();
    let l = law(0.3);
    let moves = [pass(75.0), pass(15.001), lift()];
    assert_eq!(l.skin_top(&f, &moves, 2), Some(75.3));
    // A feed after the rapid, or one 1 mm off its axis, clears nothing for it.
    let late = [pass(15.001), lift(), pass(29.0)];
    assert_eq!(l.skin_top(&f, &late, 1), Some(75.3));
    let wide = [pass(15.001), feed([-56.0, -40.0, 29.0], [-56.0, 40.0, 29.0]), lift()];
    assert_eq!(l.skin_top(&f, &wide, 2), Some(75.3));
}

#[test]
fn an_arc_feed_clears_its_band_where_its_sweep_crosses_the_axis() {
    let f = tower();
    let l = law(0.3);
    // Arcs ending on the axis at Z19 .. Z61 join Z15.001 .. Z29.001 up to Z75 - under the skin top 75.3.
    let mut moves: Vec<Move> = Vec::new();
    for z in [61.0, 47.0, 33.0, 19.0] {
        let mut m = feed([-55.0, 20.0, z], [-55.0, 0.0, z]);
        m.arc = Some(ArcMove { center: Point2::new(-55.0, 10.0), ccw: true, plane: ArcPlane::Xy });
        moves.push(m);
    }
    moves.push(pass(15.001));
    moves.push(lift());
    assert_eq!(l.skin_top(&f, &moves, moves.len() - 1), Some(75.3));
    // A half circle at Z75 from (-65, 10) to (-45, 10): counter-clockwise it
    // sweeps through (-55, 0) and closes the gap; clockwise it passes (-55, 20).
    let half = |ccw: bool| {
        let mut m = feed([-65.0, 10.0, 75.0], [-45.0, 10.0, 75.0]);
        m.arc = Some(ArcMove { center: Point2::new(-55.0, 10.0), ccw, plane: ArcPlane::Xy });
        m
    };
    let mut wide = moves.clone();
    wide.insert(0, half(false));
    assert_eq!(l.skin_top(&f, &wide, wide.len() - 1), Some(75.3));
    moves.insert(0, half(true));
    assert_eq!(l.skin_top(&f, &moves, moves.len() - 1), None);
}

#[test]
fn verify_convicts_the_rapid_through_the_skin_by_name() {
    let f = tower();
    let l = law(2.0);
    let mut path = Toolpath::default();
    path.moves.push(pass(15.001));
    path.moves.push(lift());
    path.moves.push(rapid([-55.0, 0.0, 100.0], [-150.0, 0.0, 100.0]));
    path.moves.push(rapid([-150.0, 0.0, 100.0], [-150.0, 0.0, 20.0]));
    path.moves.push(feed([-56.0, 0.0, 15.001], [-56.0, 0.0, 78.0]));
    path.moves.push(rapid([-56.0, 0.0, 78.0], [-56.0, 0.0, 100.0]));
    path.moves.push(rapid([-56.0, 0.0, 100.0], [-56.0, 0.0, 20.0]));
    let mut warns = vec![Warning::RapidInStock { at: 1 }];
    convict_rapids_through_leave(&path, &f, &l, &mut warns);
    // The drop at X-56 rides down the band its fed lift cleared (Z15.001 to Z92): clear.
    assert_eq!(warns, vec![Warning::RapidInStock { at: 1 }]);
    // A drop beside the wall where nothing of the op fed: convicted.
    path.moves.push(rapid([-56.0, 0.0, 20.0], [-56.0, 0.0, 100.0]));
    path.moves.push(rapid([-56.0, 10.0, 100.0], [-56.0, 10.0, 16.0]));
    convict_rapids_through_leave(&path, &f, &l, &mut warns);
    assert_eq!(warns, vec![Warning::RapidInStock { at: 1 }, Warning::RapidInStock { at: 8 }]);
}

#[test]
fn a_rapid_that_drifts_more_than_the_vertical_tolerance_is_not_vertical() {
    assert!(is_vertical_rapid(&rapid([0.0, 0.0, 0.0], [VERTICAL_TOL * 0.5, 0.0, 10.0])));
    assert!(!is_vertical_rapid(&rapid([0.0, 0.0, 0.0], [VERTICAL_TOL * 2.0, 0.0, 10.0])));
    assert!(!is_vertical_rapid(&feed([0.0, 0.0, 0.0], [0.0, 0.0, 10.0])));
}

#[test]
fn a_bull_nose_clears_the_full_radius_only_over_its_corner() {
    // The pre-review's FP3: D50 R4, 14 mm flutes, levels 13 mm apart. On
    // paper the bands Z67..81, Z54..68, ... join; at the full radius each
    // starts 4 mm higher, so a strip of skin stands at every joint.
    let f = tower();
    let Some(bull) = LeaveLaw::of(25.0, 0.3, 0.0, 14.0, 4.0) else { panic!("law") };
    let moves = [pass(67.0), pass(54.0), pass(41.0), pass(28.0), pass(15.001), lift()];
    assert_eq!(bull.skin_top(&f, &moves, 5), Some(75.3));
    // A flat end mill's bands do join there.
    assert_eq!(law(0.3).skin_top(&f, &moves, 5), None);
    // 6 mm levels join under the corner too.
    let mut close: Vec<Move> = (0..11).map(|k| pass(75.0 - 6.0 * f64::from(k))).collect();
    close.push(pass(15.001));
    close.push(lift());
    assert_eq!(bull.skin_top(&f, &close, close.len() - 1), None);
}

#[test]
fn a_level_that_passed_farther_than_feed_near_clears_nothing() {
    // Levels from Z75 down that rode 0.06 mm off the rapid's axis: their
    // bands do not count, and the lift meets the skin.
    let f = tower();
    let off = |z: f64| feed([-55.06, -40.0, z], [-55.06, 0.0, z]);
    let mut moves: Vec<Move> = (0..11).map(|k| off(75.0 - 6.0 * f64::from(k))).collect();
    moves.push(pass(15.001));
    moves.push(lift());
    assert_eq!(law(0.3).skin_top(&f, &moves, moves.len() - 1), Some(75.3));
    // Within FEED_NEAR (0.04 mm off) they count.
    let near = |z: f64| feed([-55.04, -40.0, z], [-55.04, 0.0, z]);
    let mut moves: Vec<Move> = (0..11).map(|k| near(75.0 - 6.0 * f64::from(k))).collect();
    moves.push(pass(15.001));
    moves.push(lift());
    assert_eq!(law(0.3).skin_top(&f, &moves, moves.len() - 1), None);
}

/// #6174: a block with its top at Z10 and its wall at X-30.
fn block() -> Vec<Triangle> {
    let (x0, x1, y0, y1, z1) = (-30.0, 30.0, -20.0, 20.0, 10.0);
    let quad = |a: [f64; 3], b: [f64; 3], c: [f64; 3], d: [f64; 3]| [tri(a, b, c), tri(a, c, d)];
    let mut f = Vec::new();
    f.extend(quad([x0, y0, z1], [x1, y0, z1], [x1, y1, z1], [x0, y1, z1]));
    f.extend(quad([x0, y1, 0.0], [x0, y0, 0.0], [x0, y0, z1], [x0, y1, z1]));
    f
}

fn ball() -> LeaveLaw {
    match LeaveLaw::of(5.0, 2.0, 0.0, 20.0, 5.0) {
        Some(l) => l,
        None => panic!("the ball law stands for a leave of 2 ahead"),
    }
}

#[test]
fn a_downward_rapid_that_ends_beside_the_wall_with_no_feed_there_meets_the_skin() {
    // The review probe of #5785: the ball reaches the skin band over Z8, fresh.
    let moves = [rapid([-34.0, 0.0, 50.0], [-34.0, 0.0, 8.0])];
    assert_eq!(ball().skin_top(&block(), &moves, 0), Some(12.0));
    // A rapid that ends at the skin's top clears it: nothing above Z12 stands.
    let high = [rapid([-34.0, 0.0, 50.0], [-34.0, 0.0, 12.0])];
    assert_eq!(ball().skin_top(&block(), &high, 0), None);
}

#[test]
fn a_lift_after_a_feed_at_its_foot_keeps_its_result() {
    let f = block();
    let fed = feed([-34.0, -40.0, 8.0], [-34.0, 0.0, 8.0]);
    // The feed's band runs from Z13 up: the skin (top Z12) was cleared by it.
    let lift = [fed, rapid([-34.0, 0.0, 8.0], [-34.0, 0.0, 50.0])];
    assert_eq!(ball().skin_top(&f, &lift, 1), None);
    // The same lift with no feed before it starts its run at Z13 as before.
    let bare = [rapid([-34.0, 0.0, 8.0], [-34.0, 0.0, 50.0])];
    assert_eq!(ball().skin_top(&f, &bare, 0), None);
    // A downward rapid after a feed at its end keeps the old result too.
    let drop = [fed, rapid([-34.0, 0.0, 50.0], [-34.0, 0.0, 8.0])];
    assert_eq!(ball().skin_top(&f, &drop, 1), None);
}

#[test]
fn the_downward_rapid_reads_the_skin_out_to_radius_plus_leave() {
    // The law reads the swept corner as the full radius (the safe side), so
    // its edge is radius + leave = 7.0 from the wall, less LEAVE_TOL.
    let f = block();
    let down = |x: f64| [rapid([x, 0.0, 50.0], [x, 0.0, 8.0])];
    assert_eq!(ball().skin_top(&f, &down(-36.998), 0), Some(12.0));
    assert_eq!(ball().skin_top(&f, &down(-37.0), 0), None);
}

#[test]
fn a_feed_under_the_foot_is_a_feed_at_it_when_its_flutes_reach_over_the_corner() {
    let f = block();
    let drop = |z: f64| [feed([-34.0, -40.0, z], [-34.0, 0.0, z]), rapid([-34.0, 0.0, 50.0], [-34.0, 0.0, 8.0])];
    // Metal the op already cut: a feed at Z7, Z5 or Z7.99 clears the skin to the foot.
    for z in [7.0, 5.0, 7.99] {
        assert_eq!(ball().skin_top(&f, &drop(z), 1), None, "{z}");
    }
    // A feed so far under that its flutes (20) stop short of Z13 clears nothing there.
    assert_eq!(ball().skin_top(&f, &drop(-20.0), 1), Some(12.0));
}

#[test]
fn a_downward_rapid_with_a_number_that_is_not_one_reads_clear_and_the_law_does_not_stand() {
    let f = block();
    for bad in [f64::NAN, f64::INFINITY] {
        assert_eq!(ball().skin_top(&f, &[rapid([-34.0, 0.0, 50.0], [-34.0, 0.0, bad])], 0), None, "{bad}");
        assert_eq!(ball().skin_top(&f, &[rapid([bad, 0.0, 50.0], [bad, 0.0, 8.0])], 0), None, "{bad}");
    }
    assert!(LeaveLaw::of(f64::NAN, 2.0, 0.0, 20.0, 5.0).is_none());
    assert!(LeaveLaw::of(5.0, f64::NAN, 0.0, 20.0, 5.0).is_none());
}

#[test]
fn the_feed_at_the_foot_is_read_within_the_tolerances() {
    let f = block();
    let drop = |fd: Move| [fd, rapid([-34.0, 0.0, 50.0], [-34.0, 0.0, 8.0])];
    let at = |z: f64| feed([-34.0, -40.0, z], [-34.0, 0.0, z]);
    // A feed at lo, and one LEAVE_TOL under or over it, is a feed at lo: the old start.
    for z in [8.0, 8.0 - LEAVE_TOL * 0.5, 8.0 + LEAVE_TOL * 0.5] {
        assert_eq!(ball().skin_top(&f, &drop(at(z)), 1), None, "{z}");
    }
    // A feed 0.01 over lo is not at lo: the corner sweeps fresh below it.
    assert_eq!(ball().skin_top(&f, &drop(at(8.01)), 1), Some(12.0));
    // A feed that passes through lo (Z4 to Z12) at the axis is at lo.
    let through = feed([-34.0, 0.0, 4.0], [-34.0, 0.0, 12.0]);
    assert_eq!(ball().skin_top(&f, &drop(through), 1), None);
    // The same feed 0.04 mm off the axis counts (FEED_NEAR 0.05); 0.06 mm off does not.
    let off = |dx: f64| feed([-34.0 - dx, -40.0, 8.0], [-34.0 - dx, 0.0, 8.0]);
    assert_eq!(ball().skin_top(&f, &drop(off(0.04)), 1), None);
    assert_eq!(ball().skin_top(&f, &drop(off(0.06)), 1), Some(12.0));
}
