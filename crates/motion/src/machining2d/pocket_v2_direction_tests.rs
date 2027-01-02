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

fn disc_at(x: f64, r: f64) -> Vec<Point2> {
    (0..128).map(|i| f64::from(i) * std::f64::consts::TAU / 128.0).map(|a| Point2::new(x + r * a.cos(), r * a.sin())).collect()
}

/// #7791 plans islands by circles and laps that run the climb way only. A
/// conventional pocket with an island is refused by name, with and without a
/// stock to leave, also where it stands beside a pocket with no island: it is
/// never cut the climb way without a word.
#[test]
fn a_conventional_pocket_with_an_island_is_refused_by_name() {
    let ring = |pts: Vec<Point2>| Ring::new(pts).expect("loop");
    let island = || ring(disc_at(0.0, 4.0).into_iter().rev().collect());
    let one = Region::new(vec![ring(disc_at(0.0, WALL)), island()]).expect("region");
    let beside = Region::new(vec![ring(disc_at(-40.0, WALL)), ring(disc_at(0.0, WALL)), island()]).expect("region");
    for walls in [&one, &beside] {
        for leave in [0.0, 0.3] {
            pocket_v2(&params(true, leave), walls, &CornerRelief::default()).expect("climb is planned");
            let e = pocket_v2(&params(false, leave), walls, &CornerRelief::default()).expect_err("refused").to_string();
            assert!(e.contains("V2 pocket does not plan conventional milling of a pocket with islands yet"), "{e}");
        }
    }
}

/// Two pockets (#7791): each one runs clockwise, as one pocket alone does.
#[test]
fn each_of_two_conventional_pockets_runs_clockwise() {
    let walls = Region::new(vec![Ring::new(disc_at(-20.0, WALL)).expect("loop"), Ring::new(disc_at(20.0, WALL)).expect("loop")]).expect("region");
    for (climb, way) in [(true, 1.0), (false, -1.0)] {
        let path = pocket_v2(&params(climb, 0.0), &walls, &CornerRelief::default()).expect("plans");
        for x in [-20.0, 20.0] {
            let mut own = path.clone();
            own.moves.retain(|m| [m.from, m.to].iter().all(|q| (q.x - x).abs() < 20.0));
            for m in &mut own.moves {
                m.from.x -= x;
                m.to.x -= x;
                if let Some(a) = &mut m.arc {
                    a.center.x -= x;
                }
            }
            let turned = way * turn(&own, 2.0);
            assert!(turned > 6.0 * std::f64::consts::TAU, "climb {climb}, the pocket at X{x}: {turned}");
        }
    }
}

/// #7795: each ring that the adapter cuts is the cut that the recipe read
/// (`plan.cuts`, the ring closed by its first point), without that closing
/// point and from any start of the same ring: the adapter adds no point and
/// drops none. A closed cut that kept its repeated point would put one
/// point in the ring twice.
#[test]
fn the_adapter_cuts_each_ring_as_the_recipe_read_it() {
    use camcraft_pathkernel::plan::Step;
    for climb in [true, false] {
        let p = params(climb, 0.0);
        let pts = (0..128).map(|i| f64::from(i) * std::f64::consts::TAU / 128.0).map(|a| Point2::new(WALL * a.cos(), WALL * a.sin())).collect();
        let walls = Region::new(vec![Ring::new(pts).expect("loop")]).expect("region");
        let kind = kind_of(&p, &walls).expect("kind");
        let r = p.tool_diameter * 0.5;
        let selection = selection_of_area(&walls).expect("selection");
        let tool = ToolShape::disc(r, 0.0, false, p.top_z - p.bottom_z + r).expect("tool");
        let bounds = Bounds::new(None, Region::empty(), p.top_z, p.bottom_z).expect("bounds");
        let material = MaterialChoice::new(p.links.ramp_angle, Some(p.helix_radius)).expect("material");
        let choice = EntryChoice::new(EntryKind::Helix, 0.0, vec![]).expect("choice").with_material(material);
        let lead = LeadIn::new(LeadKind::Arc, r, std::f64::consts::FRAC_PI_2).expect("lead");
        let z = -2.0;
        let heights = Heights::new(p.top_z - z, HELIX_AIR.min(p.clearance_z - p.top_z), p.clearance_z - z).expect("heights");
        let recipe = PocketRecipe {
            engine: PlannerEngine::New,
            kind,
            selection: &selection,
            bounds: &bounds,
            plane: WorkPlane::setup_xy(z).expect("plane"),
            tool,
            leave: V2_FINISH_ALLOWANCE,
            step: p.tiling_step(),
            start: 0.0,
            tol: PLAN_TOLERANCE,
            entry: &choice,
            entry_stage: EntryStage::new(heights, ArcChoice::new(r, 90.0).expect("arc"), FIT_TOL).expect("entry stage"),
            stock: &Solid,
            leads: SpiralLeads { lead_in: lead, out_radius: r, lift: 0.0, overlap: 0.0 },
            link: LinkPolicy::StayWhereProved,
            direction: if climb { Direction::Climb } else { Direction::Conventional },
        };
        let plan = done(pocket_recipe(&recipe).expect("recipe")).expect("done").0;
        let clearing = region(&selection, MaterialSide::Inside, &bounds, recipe.plane, tool, V2_FINISH_ALLOWANCE).expect("clearing");
        let made = steps(&plan, &clearing, heights, &choice, tool).expect("steps");
        // The flat circle of the helix comes first; the rings follow in order.
        let rings: Vec<Vec<Point2>> = made.steps().iter().filter_map(|s| if let Step::Cut(c) = s { Some(c.curve().pts().iter().map(|q| q.at()).collect()) } else { None }).skip(1).collect();
        assert!(!plan.cuts.is_empty() && rings.len() == plan.cuts.len(), "one ring for each cut: {} {}", rings.len(), plan.cuts.len());
        for (k, (ring, cut)) in rings.iter().zip(&plan.cuts).enumerate() {
            let open = &cut[..cut.len() - 1];
            assert_eq!(ring.len(), open.len(), "ring {k} (climb {climb}) has the points of its cut, no more");
            let same = |a: &Point2, b: &Point2| (a.x - b.x).abs() < 1e-9 && (a.y - b.y).abs() < 1e-9;
            let from = open.iter().position(|q| same(q, &ring[0])).expect("the ring starts on a point of its cut");
            assert!(ring.iter().enumerate().all(|(i, q)| same(q, &open[(from + i) % open.len()])), "ring {k} (climb {climb}) is its cut, in order");
        }
    }
}
