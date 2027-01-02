//! #8650 on whole operations: a 3D Pocket round a boss whose outline is
//! walked on arcs. The first plan ([`made`]) is what `main` made before
//! #8650.
//!
//! The jobs of [`LOST`] were lost when each level's fitted arcs were asked
//! ahead of the walk: with an engagement limit a level's first pass is
//! walked on its points, so the arc that the entry was moved for is never
//! cut, and the next entry was refused or crossed another feed.
//!
//! Provenance: made-up blocks with a round boss off centre, built here.

use flecs_ecs::prelude::World;

use super::*;
use HeightReference::{TopOfModel, TopOfStock};
use crate::commands::{AddTool, CreateOperation, CreatePatternFolder, GenerateOperation, History, ImportModel, SetStock, SetWcsOrigin};
use crate::geometry::Mesh;
use crate::machining3d::Entry3D;
use crate::operation::{collect_job, run_job, seed_params};
use crate::schema::{Location, PatternKind};
use crate::stock::StockShape;
use crate::tools::catalog;

/// A block to `zb` with a round boss to `top` on it: the boss is met by
/// `n` equal angles about the block's axis, its centre stands off it.
#[derive(Clone, Copy, Debug)]
struct Boss {
    half: [f64; 2],
    top: f64,
    zb: f64,
    n: usize,
    c: [f64; 2],
    r: f64,
}

impl Boss {
    fn mesh(self) -> Mesh {
        let tau = std::f64::consts::TAU;
        let [hx, hy] = self.half;
        let corner = |sx: f64, sy: f64| (sy * hy).atan2(sx * hx).rem_euclid(tau);
        let mut a: Vec<f64> = (0..self.n).map(|i| tau * i as f64 / self.n as f64).collect();
        a.extend([corner(1.0, 1.0), corner(-1.0, 1.0), corner(-1.0, -1.0), corner(1.0, -1.0)]);
        a.sort_by(f64::total_cmp);
        let q = |v: f64| (v * 1e6).round() / 1e6;
        let ring = |r: &dyn Fn(f64) -> f64, z: f64| a.iter().map(|&t| Point3::new(q(r(t) * t.cos()), q(r(t) * t.sin()), z)).collect::<Vec<_>>();
        let block = |t: f64| (hx / t.cos().abs().max(1e-9)).min(hy / t.sin().abs().max(1e-9));
        let boss = |t: f64| {
            let (s, c) = t.sin_cos();
            self.c[0] * c + self.c[1] * s + (self.r * self.r - (self.c[0] * s - self.c[1] * c).powi(2)).sqrt()
        };
        let rings = [ring(&block, 0.0), ring(&block, self.zb), ring(&boss, self.zb), ring(&boss, self.top)];
        let mut f = Vec::new();
        for i in 0..a.len() {
            let k = (i + 1) % a.len();
            for w in rings.windows(2) {
                f.push(Triangle::new(w[0][i], w[0][k], w[1][k]));
                f.push(Triangle::new(w[0][i], w[1][k], w[1][i]));
            }
            f.push(Triangle::new(Point3::new(0.0, 0.0, 0.0), rings[0][k], rings[0][i]));
            f.push(Triangle::new(Point3::new(0.0, 0.0, self.top), rings[3][i], rings[3][k]));
        }
        Mesh::from_facets(f)
    }
}

/// One 3D Pocket on a boss.
#[derive(Clone, Copy, Debug)]
struct Job {
    boss: Boss,
    /// Stock over the boss, mm.
    over: f64,
    /// What the first level is stepped down from.
    from: HeightReference,
    d: f64,
    corner: f64,
    center_cutting: bool,
    strategy: PocketStrategy,
    /// The stepover of Waterline, the load of Offset rings.
    step: f64,
    stepdown: f64,
    leave: f64,
    entry: Entry3D,
    helix: f64,
    limit: Option<f64>,
}

const G: Boss = Boss { half: [17.713, 25.139], top: 10.0, zb: 7.436, n: 72, c: [1.201, 0.452], r: 5.327 };
const H: Boss = Boss { half: [22.257, 25.182], top: 6.0, zb: 4.473, n: 48, c: [0.1756, 1.4769], r: 8.7728 };

/// The two forms of the loss: the entry refused for a plunge into solid (the first two), and a crossing in place of the
/// clean path (the others).
const LOST: [Job; 4] = [
    Job { boss: G, over: 1.0, from: TopOfModel, d: 10.0, corner: 0.0, center_cutting: false, strategy: PocketStrategy::Waterline, step: 3.819, stepdown: 2.056, leave: 0.3, entry: Entry3D::Ramp, helix: 4.4, limit: Some(0.67) },
    Job { boss: G, over: 1.0, from: TopOfModel, d: 10.0, corner: 0.0, center_cutting: false, strategy: PocketStrategy::Waterline, step: 3.8, stepdown: 1.4, leave: 0.4, entry: Entry3D::Ramp, helix: 4.4, limit: Some(0.5) },
    Job { boss: Boss { c: [1.301, 0.452], r: 5.527, ..G }, over: 1.0, from: TopOfModel, d: 10.0, corner: 0.0, center_cutting: false, strategy: PocketStrategy::OffsetRings, step: 0.167, stepdown: 1.865, leave: 0.3, entry: Entry3D::Ramp, helix: 2.199, limit: Some(0.31) },
    Job { boss: H, over: 2.0, from: TopOfStock, d: 8.0, corner: 0.8, center_cutting: false, strategy: PocketStrategy::Waterline, step: 2.801, stepdown: 1.55, leave: 0.0, entry: Entry3D::Arc, helix: 4.0, limit: Some(0.53) },
];

/// The document of `j`, with the operation `P` not generated.
fn world(j: &Job) -> (World, History) {
    let (world, mut h) = empty(j);
    fill(&world, &mut h, j, j.boss.mesh(), j.boss.half);
    (world, h)
}

/// A document with the tool of `j`.
fn empty(j: &Job) -> (World, History) {
    let world = crate::world::new_world();
    let mut h = History::default();
    let mut t = catalog().into_iter().find(|(n, _)| *n == "EM-0800-4FL").map(|(_, t)| t).expect("catalog end mill");
    t.kind = if j.corner > 0.0 { ToolKind::BullNose } else { ToolKind::EndMill };
    (t.diameter, t.corner_r, t.flute_len, t.shank_d, t.shank_len, t.center_cutting) = (j.d, j.corner, 22.0, j.d, 25.0, j.center_cutting);
    h.execute(&world, AddTool::new(&world, "T", t).expect("tool"));
    (world, h)
}

fn fill(world: &World, h: &mut History, j: &Job, part: Mesh, [hx, hy]: [f64; 2]) {
    let stock = StockShape::Box { dx: 2.0 * hx, dy: 2.0 * hy, dz: j.boss.top + j.over };
    h.execute(world, SetStock::new(world, stock, Default::default()).expect("stock"));
    h.execute(world, ImportModel::from_mesh("part", part));
    add(world, h, "P", j);
}

fn add(world: &World, h: &mut History, name: &str, j: &Job) {
    let mut p = seed_params(OpType::Pocket3D.ordinal());
    if let OpParams::Pocket3D { strategy, stepover, optimal_load, stepdown, stock_to_leave, entry, helix_radius, links, plunge_feed, feed, climb, top_z, .. } = &mut p {
        *top_z = Height::of(j.from, 0.0);
        (*strategy, *stepdown, *stock_to_leave, *entry, *helix_radius) = (j.strategy, j.stepdown, j.leave, j.entry, j.helix);
        if j.strategy == PocketStrategy::Waterline { *stepover = j.step } else { *optimal_load = j.step }
        (*feed, *plunge_feed, *climb) = (900.0, 300.0, true);
        if let Some(l) = j.limit {
            links.approach.max_engagement = l;
        }
    }
    h.execute(world, CreateOperation::new(world, name, "T", SrcRef::Entity("part".into()), p).expect("create"));
}

type Made = Result<(Toolpath, Vec<Warning>), GenError>;

/// The first plan of `P` alone, and what Generate keeps.
fn made(world: &World) -> (Made, Made) {
    let e = crate::model::find_by_name(world, "P").expect("op");
    let op = crate::model::operation_of(world, &e).expect("operation");
    let first = run_job(collect_job(world, &op, "P").expect("collect"));
    (first, crate::operation::generate(world, &op, "P"))
}

fn held(w: &[Warning]) -> bool {
    w.iter().any(Warning::blocks_post)
}

#[test]
fn a_job_that_posts_keeps_its_first_plan() {
    for j in LOST {
        let (world, mut h) = world(&j);
        let (first, kept) = made(&world);
        let (first, kept) = (first.unwrap_or_else(|e| panic!("{j:?}: {e}")), kept.unwrap_or_else(|e| panic!("{j:?}: {e}")));
        assert!(!held(&first.1) && first.0.moves.iter().any(|m| m.arc.is_some()), "{j:?}: the first plan posts, and walks arcs");
        assert!(kept == first, "{j:?}: moves, notes and findings are the first plan's");
        // The command that every way to generate runs.
        h.execute(&world, GenerateOperation::new(&world, "P").expect("generate"));
        let e = crate::model::find_by_name(&world, "P").expect("op");
        assert!(crate::model::toolpath_of(&world, &e).expect("path").path.moves == first.0.moves);
    }
}

/// Jobs whose first plan is held for a link across an arc of the pass that it starts. The first one has an engagement
/// limit and a link longer than the tool is wide.
const HELD: [Job; 3] = [
    Job {
        boss: Boss { half: [19.8, 18.0], top: 6.0, zb: 2.5, n: 48, c: [0.5, 0.1], r: 5.7 },
        center_cutting: true,
        step: 0.27,
        stepdown: 1.7,
        leave: 0.3,
        entry: Entry3D::Helix,
        helix: 5.0,
        limit: Some(0.4),
        ..RINGS
    },
    Job {
        boss: Boss { half: [16.1, 17.5], top: 6.0, zb: 2.1, n: 72, c: [0.0, -1.3], r: 7.1 },
        over: 0.0,
        d: 8.0,
        stepdown: 3.9,
        leave: 0.3,
        helix: 3.2,
        limit: Some(0.6),
        ..RINGS
    },
    RINGS,
];

const RINGS: Job = Job {
    boss: Boss { half: [18.7, 17.0], top: 6.0, zb: 2.8, n: 72, c: [-0.1, 0.0], r: 7.5 },
    over: 1.0,
    from: TopOfStock,
    d: 10.0,
    corner: 0.0,
    center_cutting: false,
    strategy: PocketStrategy::OffsetRings,
    step: 0.21, stepdown: 4.0, leave: 0.0,
    entry: Entry3D::Arc, helix: 2.5,
    limit: None,
};

/// A job held for a link across an arc, whose second plan is refused.
const REFUSED: Job = Job {
    boss: Boss { half: [17.2, 16.0], top: 6.0, zb: 3.2, n: 72, c: [-0.5, -1.3], r: 6.1 },
    d: 8.0,
    strategy: PocketStrategy::Waterline,
    step: 2.32,
    stepdown: 1.6,
    entry: Entry3D::Ramp,
    helix: 3.2,
    limit: Some(0.4),
    ..RINGS
};

/// The same, whose second plan is held for a plunge into solid.
const HELD_TWICE: Job = Job { boss: Boss { half: [17.5, 16.3], top: 6.0, zb: 3.3536, n: 72, c: [1.0541, 1.0853], r: 7.9331 }, d: 6.0, step: 0.1853, stepdown: 2.1884, leave: 0.3, entry: Entry3D::Ramp, helix: 3.0, limit: Some(0.8), ..RINGS };

#[test]
fn a_job_held_for_a_link_across_an_arc_is_planned_off_it() {
    for j in HELD {
        let (world, _) = world(&j);
        let (first, kept) = made(&world);
        let (first, kept) = (first.expect("first"), kept.expect("kept"));
        assert!(crossed_arcs(&first.0, &first.1).is_some(), "{j:?}: held for a link across an arc: {:?}", first.1);
        assert!(j.limit != HELD[0].limit || link(&first) > j.d, "the pass after a link longer than the tool is wide is walked on arcs under a limit too");
        assert!(!held(&kept.1), "{j:?}: {:?}", kept.1);
        assert_eq!(kept.0.notes, first.0.notes, "{j:?}");
    }
}

#[test]
fn a_turned_work_offset_is_planned_off_the_arcs_in_its_own_frame() {
    // The part, its block and the work offset turned by a quarter about Z: the same job in the frame that it is planned in.
    for j in HELD {
        let (world, mut h) = empty(&j);
        let turn = |p: Point3| Point3::new(-p.y, p.x, p.z);
        let part = Mesh::from_facets(j.boss.mesh().facets.iter().map(|t| Triangle::new(turn(t.a), turn(t.b), turn(t.c))).collect());
        let half = std::f64::consts::FRAC_1_SQRT_2;
        h.execute(&world, SetWcsOrigin::new(&world, Location { pos: Point3::new(0.0, 0.0, 0.0), rot: [0.0, 0.0, half, half] }).expect("WCS"));
        fill(&world, &mut h, &j, part, [j.boss.half[1], j.boss.half[0]]);
        let (first, kept) = made(&world);
        let (first, kept) = (first.expect("first"), kept.expect("kept"));
        assert!(crossed_arcs(&first.0, &first.1).is_some(), "{j:?}: held for a link across an arc: {:?}", first.1);
        assert!(!held(&kept.1), "{j:?}: {:?}", kept.1);
        let plain = made(&self::world(&j).0).1.expect("the job as it was").0;
        let same = |a: &Move, b: &Move| { let p = turn(a.to); (p.x - b.to.x).abs().max((p.y - b.to.y).abs()).max((p.z - b.to.z).abs()) < 1e-3 };
        assert!(plain.moves.len() == kept.0.moves.len() && plain.moves.iter().zip(&kept.0.moves).all(|(a, b)| same(a, b)), "{j:?}: the same spot is taken");
    }
}

#[test]
fn a_member_of_a_pattern_folder_is_planned_off_the_arcs_too() {
    let j = HELD[0];
    let (world, mut h) = empty(&j);
    let [hx, hy] = j.boss.half;
    // `A` stands ahead at the first place only: the member is made two times (`member`).
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 2.0 * hx, dy: 2.0 * hy, dz: j.boss.top + j.over }, Default::default()).expect("stock"));
    h.execute(&world, ImportModel::from_mesh("part", j.boss.mesh()));
    add(&world, &mut h, "A", &Job { stepdown: 3.0, leave: 1.0, limit: None, ..j });
    h.execute(&world, GenerateOperation::new(&world, "A").expect("generate A"));
    add(&world, &mut h, "P", &j);
    let row = PatternKind::Linear { dir: [1.0, 0.0, 0.0], count: 2, spacing: 60.0 };
    h.execute(&world, CreatePatternFolder::new(&world, &row, Default::default(), &["P".to_owned()]).expect("folder"));
    let op = crate::model::operation_of(&world, &crate::model::find_by_name(&world, "P").expect("op")).expect("operation");
    assert!(collect_job(&world, &op, "P").expect("collect").alone.is_some(), "a job for the operation in no folder too");
    let (first, kept) = made(&world);
    let (first, kept) = (first.expect("first"), kept.expect("kept"));
    assert!(crossed_arcs(&first.0, &first.1).is_some(), "held for a link across an arc: {:?}", first.1);
    assert!(!held(&kept.1), "{:?}", kept.1);
}

/// The plan of `job` with the arcs that are on this thread now.
fn unguarded(mut job: GenJob) -> (Toolpath, Vec<Warning>) {
    job.settle_prior();
    v2::dispatch(job).expect("planned")
}

#[test]
fn arcs_of_another_job_on_the_thread_change_no_plan() {
    // A thread of the pool that waits in one job's second plan can take another job (`held_stock_piece` waits so). The arcs
    // that would move this one are its own first path's.
    let (held_job, _) = world(&HELD[0]);
    let e = crate::model::find_by_name(&held_job, "P").expect("op");
    let op = crate::model::operation_of(&held_job, &e).expect("operation");
    let alone = || collect_job(&held_job, &op, "P").expect("collect");
    let first = run_job(alone()).expect("first");
    let arcs = crossed_arcs(&first.0, &first.1).expect("held for a link across an arc");
    {
        let _other = keep_off::Scope::install(arcs.clone());
        assert!(unguarded(alone()) != first, "with no guard the arcs of the other job move the entry");
        assert!(run_job(alone()).expect("planned") == first, "moves, notes and findings are those without the other job");
    }
    // A job that posts, with its second plan at hand.
    let (posts, _) = world(&LOST[0]);
    let kept = made(&posts).1.expect("kept");
    let foreign: Vec<Move> = kept.0.moves.iter().filter(|m| m.arc.is_some()).chain(&arcs).copied().collect();
    let _other = keep_off::Scope::install(foreign);
    assert!(made(&posts).1.expect("kept") == kept);
}

#[test]
fn a_second_plan_leaves_no_arcs_behind() {
    let (next, _) = world(&HELD[0]);
    let e = crate::model::find_by_name(&next, "P").expect("op");
    let op = crate::model::operation_of(&next, &e).expect("operation");
    // Not through the guard of `dispatch`: arcs that were left on the thread would move this plan.
    let plan = || unguarded(collect_job(&next, &op, "P").expect("collect"));
    let clean = plan();
    for (what, j) in [("taken", HELD[1]), ("refused", REFUSED), ("held too", HELD_TWICE)] {
        let (first, kept) = made(&world(&j).0);
        let (first, kept) = (first.expect("first"), kept.expect("kept"));
        assert!(crossed_arcs(&first.0, &first.1).is_some(), "{what}: a second plan is made");
        assert_eq!(kept == first, what != "taken", "{what}: a second path that the post does not take changes nothing");
        assert!(plan() == clean, "after a second plan that was {what}");
    }
}

/// The length of the straight feed of the first crossing.
fn link(made: &(Toolpath, Vec<Warning>)) -> f64 {
    let at = made.1.iter().find_map(|w| match w { Warning::Crossing { moves } => Some(*moves), _ => None }).expect("a crossing");
    let m = at.map(|k| made.0.moves[k]).into_iter().find(|m| m.arc.is_none()).expect("a straight feed");
    (m.to.x - m.from.x).hypot(m.to.y - m.from.y)
}

/// Numbers in 0..1 (the mix of Steele, Lea and Flood, "Fast splittable pseudorandom number generators").
struct Mix(u64);

impl Mix {
    fn unit(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let z = (self.0 ^ (self.0 >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        let z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64
    }

    fn within(&mut self, a: f64, b: f64) -> f64 {
        a + (b - a) * self.unit()
    }

    fn of<T: Copy>(&mut self, all: &[T]) -> T {
        all[((self.unit() * all.len() as f64) as usize).min(all.len() - 1)]
    }
}

fn random(seed: u64) -> Job {
    let mut g = Mix(seed);
    let d = g.of(&[6.0, 8.0, 10.0, 12.0]);
    let half = [g.within(15.0, 20.0), g.within(15.0, 20.0)];
    let top = 6.0;
    let strategy = g.of(&[PocketStrategy::Waterline, PocketStrategy::OffsetRings]);
    let load = g.within(0.15, 0.45);
    Job {
        boss: Boss { half, top, zb: g.within(2.0, 4.0), n: g.of(&[24, 48, 72, 120]), c: [g.within(-1.5, 1.5), g.within(-1.5, 1.5)], r: g.within(5.0, 9.0) },
        over: g.of(&[0.0, 1.0]),
        from: TopOfStock,
        d,
        corner: g.of(&[0.0, 0.0, 0.1 * d]),
        center_cutting: g.unit() < 0.4,
        strategy,
        step: if strategy == PocketStrategy::Waterline { load * d * 0.8 } else { load },
        stepdown: g.within(1.5, 4.0),
        leave: g.of(&[0.0, 0.3]),
        entry: g.of(&[Entry3D::Ramp, Entry3D::Helix, Entry3D::Plunge, Entry3D::Arc]),
        helix: d * g.of(&[0.25, 0.4, 0.5]),
        limit: g.of(&[None, Some(0.4), Some(0.6), Some(0.8)]),
    }
}

#[test]
fn over_random_jobs_only_a_held_path_changes_and_only_for_a_better_one() {
    let (mut posted, mut repaired) = (0, 0);
    // 80 jobs in a row, two of them held for such a link and repaired.
    for seed in 71..=150 {
        let j = random(seed);
        let (world, _) = world(&j);
        match made(&world) {
            (Err(first), kept) => assert_eq!(kept.err().map(|e| e.to_string()), Some(first.to_string()), "seed {seed}: the first refusal stands"),
            (Ok(first), kept) => {
                let kept = kept.unwrap_or_else(|e| panic!("seed {seed} {j:?}: the first plan is made, the kept one is refused: {e}"));
                if !held(&first.1) {
                    posted += 1;
                    assert!(kept == first, "seed {seed} {j:?}: it posts, and another path is kept");
                } else if kept != first {
                    repaired += 1;
                    assert!(!held(&kept.1), "seed {seed} {j:?}: a held path in place of a held one: {:?}", kept.1);
                    assert!(kept.0.notes.iter().all(|n| first.0.notes.contains(n)), "seed {seed} {j:?}: a new note");
                }
            }
        }
    }
    assert!(posted >= 60 && repaired >= 1, "the jobs show both sides: {posted} post, {repaired} repaired");
}

#[path = "clear_link_carried_tests.rs"]
mod carried;
