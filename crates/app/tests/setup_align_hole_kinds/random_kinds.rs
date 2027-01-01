//! #10170: random jobs for each kind of work that no proof reads: a lathe, turning on a mill-turn, a wire
//! machine, a stop of the program (M0, M1, and the pause between two setups with one work offset), and a
//! table that is turned with no path that tilts. No program of them posts with no question while it
//! strikes a fixture of another setup. The judge is our own and reads the posted text; it uses no code
//! of the check. `cargo --config "env.CAMCRAFT_RANDOM_JOBS='1600'"` reads 200 fixtures for each kind,
//! and it prints the counts.
//! Provenance: our own jobs, the words of RS-274 / ISO 6983, and the turn of a point about a line.
use super::between_cuts::{body, made, post, select};
use super::every_post::{mill_posts, mount};
use super::no_proof::{document, slot, slow, stock, tool, trunnion, turned, wire};
use super::posted_moves::{can_strike, strikes};
use super::posted_words::in_iso;
use super::random_job::{Random, raw_stock_only};
use super::*;
use camcraft_app::commands::{ActivateSetup, AddProgramEntry, ConfirmFixturesOff, CreateSetup, DeleteEntity, LoadMachine, SetSetupWcsFromPivot};
use camcraft_app::fixture_elsewhere::questions;
use camcraft_app::post::AfterOperation;

const QUESTION: &str = "Are they all off the machine";
/// A strike that is not so deep, mm, is no answer of the judge.
const DEEP: f64 = 0.2;
/// The fixtures that each job is read with.
const FIXTURES: u64 = 5;

/// An upright box: its low and its high corner.
#[derive(Clone, Copy, Debug)]
struct Jaw {
    lo: [f64; 3],
    hi: [f64; 3],
}

impl Jaw {
    fn meets(&self, lo: [f64; 3], hi: [f64; 3]) -> bool {
        (0..3).all(|k| self.lo[k] + DEEP < hi[k] && self.hi[k] - DEEP > lo[k])
    }

    fn holds(&self, p: [f64; 3], wide: f64) -> bool {
        (0..3).all(|k| p[k] > self.lo[k] - wide && p[k] < self.hi[k] + wide)
    }

    /// The distance of the box from the line through the origin along this axis.
    fn off_line(&self, axis: usize) -> f64 {
        (0..3).filter(|k| *k != axis).map(|k| 0.0_f64.clamp(self.lo[k], self.hi[k])).fold(0.0, f64::hypot)
    }
}

/// A job, the name of its post, and what it says.
type Job = (World, History, &'static str, String);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Kind {
    Lathe,
    MillTurn,
    Wire,
    ProgramStop,
    OptionalStop,
    PauseBetweenSetups,
    /// An upright cut on a mill with one rotary table.
    Upright,
    /// The post turns an A/B trunnion for each setup.
    TrunnionIndex,
}

const KINDS: [Kind; 8] =
    [Kind::Lathe, Kind::MillTurn, Kind::Wire, Kind::ProgramStop, Kind::OptionalStop, Kind::PauseBetweenSetups, Kind::Upright, Kind::TrunnionIndex];

/// Two cuts with a stop between them, often with one tool.
fn stopped(r: &mut Random, kind: Kind) -> Job {
    let (world, mut h) = document(|w| LoadMachine::builtin(w, "VMC 3-axis").expect("the machine"));
    stock(&world, &mut h, StockShape::Box { dx: 100.0, dy: 60.0, dz: 20.0 }, -10.0);
    let second = if r.below(4) == 0 { "EM-1000-4FL" } else { "EM-0400-2FL" };
    tool(&world, &mut h, "EM-0400-2FL");
    if second != "EM-0400-2FL" {
        tool(&world, &mut h, second);
    }
    let (xs, clear) = ([r.from(-44.0, 44.0), r.from(-44.0, 44.0)], [r.from(18.0, 60.0), r.from(18.0, 45.0)]);
    slot(&world, &mut h, "A", "EM-0400-2FL", [xs[0], r.from(-20.0, 20.0)], (10.0, clear[0]));
    match kind {
        Kind::ProgramStop => h.execute(&world, AddProgramEntry::new(&world, AfterOperation::ProgramStop, Some("A")).expect("a stop")),
        Kind::OptionalStop => h.execute(&world, AddProgramEntry::new(&world, AfterOperation::OptionalStop, Some("A")).expect("a stop")),
        // The program pauses between two setups when nobody says something else.
        _ => {
            h.execute(&world, CreateSetup::new(&world, Some("Setup3"), Some("Setup1")).expect("a third setup"));
            h.execute(&world, ActivateSetup::new(&world, Some("Setup3")).expect("activate"));
        }
    }
    slot(&world, &mut h, "B", second, [xs[1], r.from(-20.0, 20.0)], (10.0, clear[1]));
    h.execute(&world, ActivateSetup::new(&world, Some("Setup1")).expect("activate"));
    // RichAuto has one tool for a program, and some posts refuse each stop by name.
    let stops = |n: &str| !["Heidenhain Klartext", "Makera Carvera"].contains(&n) && posting::builtin_post_text(n).is_ok_and(|text| text.contains("afterModes"));
    let posts: Vec<&str> = mill_posts().into_iter().filter(|n| stops(n) && (!n.contains("RichAuto") || second == "EM-0400-2FL")).collect();
    let name = posts[r.below(posts.len())];
    mount(&world, &mut h, name);
    (world, h, name, format!("slots at X {xs:.2?}, clearance {clear:.2?}, second tool {second}, {name}"))
}

/// A bar of 19.05 mm square on the line of the rotary table, and one slot on top of it.
fn upright(r: &mut Random) -> Job {
    let (world, mut h) = document(|w| LoadMachine::builtin(w, "Tormach 770MX + microARC 4").expect("the machine"));
    select(&world, &mut h, "Tormach PathPilot");
    h.execute(&world, SetSetupWcsFromPivot::new(&world, "Setup1", Some([0.0; 3])).expect("the pivot"));
    let at = Location { pos: Point3::new(-19.05, 0.0, -9.525), ..Default::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 38.1, dy: 19.05, dz: 19.05 }, at).expect("the bar"));
    tool(&world, &mut h, "EM-0400-2FL");
    slow(&world);
    let (x, clear) = (r.from(-28.0, -10.0), r.from(15.0, 40.0));
    slot(&world, &mut h, "Slot", "EM-0400-2FL", [x, 0.0], (9.525, clear));
    (world, h, "Tormach PathPilot", format!("a slot at X {x:.2}, clearance {clear:.2}"))
}

fn job(r: &mut Random, kind: Kind) -> Job {
    match kind {
        Kind::Lathe | Kind::MillTurn => {
            let (clear, machine) = (r.from(32.0, 60.0), if kind == Kind::Lathe { "Lathe" } else { "Mill-turn" });
            let (world, h) = turned(machine, clear);
            (world, h, "Fanuc Lathe", format!("clearance {clear:.2}"))
        }
        Kind::Wire => {
            let xs = [r.from(-38.0, -14.0), r.from(14.0, 38.0)];
            let (world, h) = wire(xs);
            (world, h, "Sodick Wire EDM (Mark 21)", format!("punches at X {xs:.2?}"))
        }
        Kind::ProgramStop | Kind::OptionalStop | Kind::PauseBetweenSetups => stopped(r, kind),
        Kind::Upright => upright(r),
        Kind::TrunnionIndex => {
            let (x, clear) = (r.from(-10.0, 10.0), r.from(16.0, 40.0));
            let (world, h) = trunnion(x, clear);
            (world, h, "Haas", format!("a slot at X {x:.2}, clearance {clear:.2}"))
        }
    }
}

/// Where the fixtures of a kind stand: about the work, and some far from it.
fn jaw(r: &mut Random, kind: Kind) -> Jaw {
    // The middle of the work, and how far from it a middle goes on each axis.
    let (mid, out) = match kind {
        Kind::Lathe | Kind::MillTurn => ([0.0, 0.0, 15.0], [45.0, 30.0, 25.0]),
        Kind::Wire => ([0.0, 0.0, 10.0], [70.0, 45.0, 20.0]),
        Kind::ProgramStop | Kind::OptionalStop | Kind::PauseBetweenSetups => ([0.0, 0.0, 10.0], [70.0, 50.0, 40.0]),
        Kind::Upright => ([-19.0, 0.0, -12.0], [40.0, 30.0, 25.0]),
        Kind::TrunnionIndex => ([0.0, 0.0, -10.0], [40.0, 40.0, 30.0]),
    };
    let far = if r.below(6) == 0 { [3000.0, 0.0, 0.0] } else { [0.0; 3] };
    let half = [0; 3].map(|_| r.from(2.0, 11.0));
    let at = [0, 1, 2].map(|k| mid[k] + far[k] + r.from(-out[k], out[k]));
    Jaw { lo: [0, 1, 2].map(|k| at[k] - half[k]), hi: [0, 1, 2].map(|k| at[k] + half[k]) }
}

fn word(line: &str, letter: char) -> Option<f64> {
    line.split(' ').find_map(|w| w.strip_prefix(letter)?.parse().ok())
}

/// The places that the posted G0 and G1 go to, 0.2 mm apart, as (first word, second word).
fn way(program: &str, second: char) -> Vec<[f64; 2]> {
    let (mut at, mut out): (Option<[f64; 2]>, Vec<[f64; 2]>) = (None, Vec::new());
    for line in program.lines().filter(|l| ["G0", "G00", "G01", "G1", "G40"].contains(&l.split(' ').next().unwrap_or_default())) {
        let to = match (word(line, 'X'), word(line, second), at) {
            (Some(a), Some(b), _) => [a, b],
            (a, b, Some(p)) if a.is_some() || b.is_some() => [a.unwrap_or(p[0]), b.unwrap_or(p[1])],
            _ => continue,
        };
        let from = at.unwrap_or(to);
        let steps = ((to[0] - from[0]).hypot(to[1] - from[1]) / 0.2).ceil().max(1.0);
        out.extend((0..=steps as usize).map(|i| [0, 1].map(|k| from[k] + (to[k] - from[k]) * i as f64 / steps)));
        at = Some(to);
    }
    assert!(out.len() > 20, "the judge reads the moves:\n{program}");
    out
}

/// Can the work of 40 x 40 x 10 mm meet the jaw in a pose of the trunnion, each A with each C?
fn trunnion_meets(jaw: &Jaw) -> bool {
    let at = |k: usize, i: usize| jaw.lo[k] + DEEP + (jaw.hi[k] - jaw.lo[k] - 2.0 * DEEP) * i as f64 / 5.0;
    (0..72).any(|a| {
        let (sin, cos) = (f64::from(a) * 5.0).to_radians().sin_cos();
        (0..216).any(|i| {
            let p = [at(0, i % 6), at(1, i / 6 % 6), at(2, i / 36)];
            let (y, z) = (p[1] * cos + p[2] * sin, p[2] * cos - p[1] * sin);
            // About its own line the square of 40 mm goes over each point of its disc of 20 mm, and of its
            // corners to 28.28 mm.
            (0.0..10.0).contains(&z) && p[0].hypot(y) < 20.0 * std::f64::consts::SQRT_2
        })
    })
}

/// Does the program strike the jaw, or can it from a place that the program does not state?
fn through(world: &World, kind: Kind, name: &str, program: &str, jaw: &Jaw) -> bool {
    // An operator can move X and Y at a stop: `G28` alone ends at an unknown place for the judge.
    let milled = |stops: bool| {
        let stop = |l: &str| stops && ["M0", "M00", "M1", "M01"].iter().any(|m| l.split(' ').any(|w| w == *m));
        let text: Vec<&str> = program.lines().map(|l| if stop(l) { "G28" } else { l }).collect();
        let text = in_iso(name, &text.join("\n"));
        can_strike(world, &text, false) || strikes(world, &text) == Some(true)
    };
    match kind {
        // The bar turns, and the tip goes at Y0 with X as a diameter.
        Kind::Lathe | Kind::MillTurn => {
            let bar = jaw.off_line(2) < 25.0 - DEEP && jaw.lo[2] + DEEP < 30.0 && jaw.hi[2] - DEEP > 0.0;
            bar || way(program, 'Z').iter().any(|[x, z]| jaw.holds([x / 2.0, 0.0, *z], -DEEP))
        }
        // The wire goes through the whole height of the plate, and no steel is in the plate.
        Kind::Wire => {
            let plate = ([-50.0, -30.0, 0.0], [50.0, 30.0, 20.0]);
            let high = jaw.lo[2] + DEEP < 20.0 && jaw.hi[2] - DEEP > 0.0;
            let mid = f64::midpoint(jaw.lo[2], jaw.hi[2]);
            jaw.meets(plate.0, plate.1) || (high && way(program, 'Y').iter().any(|[x, y]| jaw.holds([*x, *y, mid], 0.0)))
        }
        Kind::ProgramStop | Kind::OptionalStop | Kind::PauseBetweenSetups => milled(true),
        // The corner of the bar goes round at 13.47 mm from the line, from an angle that nobody states.
        Kind::Upright => {
            let turns = jaw.off_line(0) < 9.525_f64.hypot(9.525) - DEEP && jaw.lo[0] + DEEP < 0.0 && jaw.hi[0] - DEEP > -38.1;
            turns || milled(false)
        }
        Kind::TrunnionIndex => trunnion_meets(jaw) || milled(false),
    }
}

/// [posts with no question, asks, another refusal], through the jaw and clear; and the wrong ones.
#[derive(Default)]
struct Counts {
    through: [usize; 3],
    clear: [usize; 3],
    wrong: Vec<String>,
    refused: Vec<String>,
}

fn read(seed: u64, kind: Kind, all: &mut Counts) {
    let mut r = Random(seed);
    let (world, mut h, name, said) = job(&mut r, kind);
    raw_stock_only(&world, &mut h);
    made(&world, &mut h);
    for i in 0..FIXTURES {
        let (jaw, fixture) = (jaw(&mut r, kind), format!("Jaw {i}"));
        let mid = |k: usize| f64::midpoint(jaw.lo[k], jaw.hi[k]);
        let long = |k: usize| jaw.hi[k] - jaw.lo[k];
        body(&world, &mut h, &fixture, (mid(0), mid(1)), (long(0), long(1)), (jaw.lo[2], jaw.hi[2]));
        let first = post(&world);
        let asks = first.as_ref().is_err_and(|why| why.contains(QUESTION));
        let waits: Vec<String> = questions(&world).into_iter().filter(|q| !q.answered).filter_map(|q| q.setup).collect();
        waits.iter().for_each(|s| h.execute(&world, ConfirmFixturesOff::yes(&world, s).expect("a question that waits")));
        let job = || format!("{kind:?} {seed}: {said}; {jaw:.2?}");
        match post(&world) {
            Ok(program) => {
                let hit = through(&world, kind, name, &program, &jaw);
                let how = if first.is_ok() { 0 } else if asks { 1 } else { 2 };
                (if hit { &mut all.through } else { &mut all.clear })[how] += 1;
                if hit && first.is_ok() {
                    all.wrong.push(job());
                }
            }
            Err(why) => all.refused.push(format!("{}: {}", job(), why.chars().take(200).collect::<String>())),
        }
        h.execute(&world, DeleteEntity::new(&world, &fixture).expect("no fixture"));
    }
}

#[test]
fn no_kind_of_work_posts_through_a_fixture_of_another_setup_with_no_question() {
    let jobs: u64 = std::env::var("CAMCRAFT_RANDOM_JOBS").ok().and_then(|n| n.parse().ok()).unwrap_or(120);
    let each = (jobs / (KINDS.len() as u64 * FIXTURES)).max(3);
    const LANES: u64 = 4;
    let lane = |k: u64| {
        let one = |kind: Kind| {
            let mut all = Counts::default();
            (0..each).filter(|i| i % LANES == k).for_each(|i| read(10_402_000 + i * 7919 + kind as u64 * 104_729, kind, &mut all));
            all
        };
        KINDS.map(one)
    };
    let mut all: Vec<(Kind, Counts)> = KINDS.into_iter().map(|kind| (kind, Counts::default())).collect();
    std::thread::scope(|s| {
        let lanes: Vec<_> = (0..LANES).map(|k| s.spawn(move || lane(k))).collect();
        for one in lanes {
            for ((_, to), more) in all.iter_mut().zip(one.join().expect("a lane")) {
                (0..3).for_each(|i| to.through[i] += more.through[i]);
                (0..3).for_each(|i| to.clear[i] += more.clear[i]);
                to.wrong.extend(more.wrong);
                to.refused.extend(more.refused);
            }
        }
    });
    println!("{} fixtures for each kind; [posts with no question, asks, another refusal]", each * FIXTURES);
    for (kind, n) in &all {
        println!("{kind:?}: strikes {:?}, clear {:?}, no program {}", n.through, n.clear, n.refused.len());
        n.refused.iter().chain(&n.wrong).for_each(|w| println!("  {w}"));
    }
    for (kind, n) in &all {
        assert!(n.through[1] > 0, "{kind:?}: the jobs say something");
        assert!(n.wrong.is_empty(), "{kind:?}: {} strike a fixture with no question:\n{}", n.wrong.len(), n.wrong.join("\n"));
    }
}
