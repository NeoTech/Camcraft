//! #7795: conventional milling on the V2 2D Pocket. Each ring and each
//! finish lap runs clockwise (the material on the left of the travel, M3),
//! the helix and its flat circle are those of climb milling, and the cuts
//! are the same curves. The laws of the app read the path against the old
//! planner (`view_prefs/planner_compare_pocket_conventional.rs`).
//! Provenance: our own tests, specced from the issue's "Done means".

use super::*;
use crate::cl::{Move, MoveKind, Toolpath};
use crate::geo2d::Loop as Ring;
use crate::links::Links;

const WALL: f64 = 15.0;

fn params(climb: bool, stock_to_leave: f64) -> PocketParams {
    PocketParams {
        tool_diameter: 6.0,
        stepover: 2.0,
        stock_to_leave,
        clearance_z: 10.0,
        top_z: 0.0,
        bottom_z: -4.0,
        stepdown: 2.0,
        feed: 600.0,
        plunge_feed: 200.0,
        climb,
        strategy: PocketStrategy::Waterline,
        retract_z: None,
        entry: Entry3D::Helix,
        helix_radius: 1.5,
        optimal_load: 0.1,
        blend_turns: false,
        blend_radius: None,
        links: Links::PLANAR,
    }
}

fn round(climb: bool, stock_to_leave: f64) -> Toolpath {
    let pts = (0..128).map(|i| f64::from(i) * std::f64::consts::TAU / 128.0).map(|a| Point2::new(WALL * a.cos(), WALL * a.sin())).collect();
    let walls = Region::new(vec![Ring::new(pts).expect("loop")]).expect("region");
    pocket_v2(&params(climb, stock_to_leave), &walls, &CornerRelief::default()).expect("V2 plans it")
}

fn flat_cut(m: &Move) -> bool {
    m.kind == MoveKind::Feed && (m.from.z - m.to.z).abs() < 1e-9 && m.to.z < 0.0
}

/// The points of a flat move, at most 0.05 mm apart.
fn sampled(m: &Move) -> Vec<Point2> {
    let tau = std::f64::consts::TAU;
    let (sweep, c, r, a0) = match &m.arc {
        None => {
            let n = ((m.to.x - m.from.x).hypot(m.to.y - m.from.y) / 0.05).ceil().clamp(1.0, 1e5) as u32;
            let at = |t: f64| Point2::new(m.from.x + (m.to.x - m.from.x) * t, m.from.y + (m.to.y - m.from.y) * t);
            return (0..=n).map(|k| at(f64::from(k) / f64::from(n))).collect();
        }
        Some(arc) => {
            let c = arc.center;
            let a0 = (m.from.y - c.y).atan2(m.from.x - c.x);
            let a1 = (m.to.y - c.y).atan2(m.to.x - c.x);
            let mut sweep = if arc.ccw { (a1 - a0).rem_euclid(tau) } else { -(a0 - a1).rem_euclid(tau) };
            if sweep.abs() < 1e-9 {
                sweep = if arc.ccw { tau } else { -tau };
            }
            (sweep, c, (m.from.x - c.x).hypot(m.from.y - c.y), a0)
        }
    };
    let n = ((sweep * r).abs() / 0.05).ceil().clamp(1.0, 1e5) as u32;
    (0..=n).map(|k| a0 + sweep * f64::from(k) / f64::from(n)).map(|a| Point2::new(c.x + r * a.cos(), c.y + r * a.sin())).collect()
}

/// The turn (radians, counter-clockwise positive) about the pocket centre of
/// the flat cuts, counted where both points stand at least `from` from it.
fn turn(path: &Toolpath, from: f64) -> f64 {
    let far = |q: &Point2| q.x.hypot(q.y) >= from;
    let mut sum = 0.0;
    for m in path.moves.iter().filter(|m| flat_cut(m)) {
        for w in sampled(m).windows(2).filter(|w| far(&w[0]) && far(&w[1])) {
            sum += (w[0].x * w[1].y - w[0].y * w[1].x).atan2(w[0].x * w[1].x + w[0].y * w[1].y);
        }
    }
    sum
}

/// The arcs of the flat cuts that run at the finish lap (the tool radius
/// plus the stock to leave from the wall): their ways round.
fn lap_arcs(path: &Toolpath, leave: f64) -> Vec<bool> {
    let lap = WALL - 3.0 - leave;
    let on = |x: f64, y: f64| (x.hypot(y) - lap).abs() < 0.01;
    path.moves.iter().filter(|m| flat_cut(m) && on(m.from.x, m.from.y) && on(m.to.x, m.to.y)).filter_map(|m| m.arc.as_ref().map(|a| a.ccw)).collect()
}

/// The helix and its flat circle: each move before the first ring.
fn entry_moves(path: &Toolpath) -> &[Move] {
    let first = path.moves.iter().position(|m| m.kind == MoveKind::Feed && m.to.z < 0.0).expect("a cut");
    let ring = path.moves[first..].iter().position(|m| flat_cut(m) && m.to.x.hypot(m.to.y) > 1.5 + 0.1).expect("a ring");
    &path.moves[..first + ring]
}

#[test]
fn a_conventional_v2_pocket_runs_each_ring_and_each_finish_lap_clockwise() {
    for leave in [0.0, 0.3] {
        let (climb, conv) = (round(true, leave), round(false, leave));
        // The rings and the laps: two levels, each about 6 turns round the
        // centre beyond the helix circle, counter-clockwise for climb.
        let (a, b) = (turn(&climb, 2.0), turn(&conv, 2.0));
        assert!(a > 6.0 * std::f64::consts::TAU, "climb turns counter-clockwise: {a}");
        assert!(b < -6.0 * std::f64::consts::TAU, "conventional turns clockwise: {b}");
        assert!((a + b).abs() < 0.5 * std::f64::consts::TAU, "the same cuts the other way round: {a} {b}");
        // The finish lap: G3 for climb, G2 for conventional, at the same radius.
        let (la, lb) = (lap_arcs(&climb, leave), lap_arcs(&conv, leave));
        assert!(!la.is_empty() && la.iter().all(|ccw| *ccw), "climb laps counter-clockwise: {la:?}");
        assert!(!lb.is_empty() && lb.iter().all(|ccw| !*ccw), "conventional laps clockwise: {lb:?}");
        // The entry is that of climb milling, as in the old planner.
        assert_eq!(entry_moves(&climb), entry_moves(&conv), "the helix does not change");
    }
}

#[test]
fn a_conventional_v2_pocket_reaches_the_same_wall_and_floor_as_climb() {
    let reach = |path: &Toolpath| path.moves.iter().filter(|m| flat_cut(m)).map(|m| m.to.x.hypot(m.to.y)).fold(0.0, f64::max);
    let levels = |path: &Toolpath| {
        let mut z: Vec<i64> = path.moves.iter().filter(|m| flat_cut(m)).map(|m| (m.to.z * 1e6).round() as i64).collect();
        z.dedup();
        z.sort_unstable();
        z.dedup();
        z
    };
    for leave in [0.0, 0.3] {
        let (climb, conv) = (round(true, leave), round(false, leave));
        let (a, b) = (reach(&climb), reach(&conv));
        assert!((a - b).abs() < 1e-6 && a <= WALL - 3.0 - leave + 1e-6, "the same lap radius: {a} {b}");
        assert_eq!(levels(&climb), levels(&conv), "the same levels");
    }
}

#[test]
fn conventional_milling_is_a_setting_that_v2_plans() {
    assert!(pocket_v2_settings(&params(false, 0.0), &CornerRelief::default()), "#7795: no refusal of conventional milling");
    let rows = PocketParams { strategy: PocketStrategy::Zigzag, ..params(false, 0.0) };
    assert!(!pocket_v2_settings(&rows, &CornerRelief::default()), "the rows stay refused");
}
