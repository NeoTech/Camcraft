//! #10170: the way from the last cut of one setup to the first cut of the next one, in one file and one
//! work offset. A stop between the two (the default), an optional stop and a trip home that lifts only Z
//! leave X and Y where they are, and then the program goes that way by itself. So a fixture of another
//! setup in the way asks, whatever the program does between the two.
//! Provenance: the finding of a review of pull request #10402, as our own jobs; the judge reads the posted
//! text (`posted_moves`).
use super::between_cuts::{body, made, select};
use super::no_proof::{document, slot, stock, tool, wire};
use super::past_the_proof::{LARGE, SMALL, after_setup1, asking, by_hand};
use super::posted_moves::strikes;
use super::posted_words::in_iso;
use super::random_job::Random;
use super::*;
use camcraft_app::commands::{ActivateSetup, AddProgramEntry, CreateSetup, DeleteEntity, LoadMachine, SetOperationSetup, SetPostOptions};
use camcraft_app::post::AfterOperation;
use camcraft_app::schema::{BetweenSetups, PostOptions};

const QUESTION: &str = "Are they all off the machine";

/// What the program does between the two setups.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Gap {
    Pause,
    OptionalStop,
    Continue,
    /// The last operation of the first setup ends with a trip home.
    Home,
}

const GAPS: [Gap; 4] = [Gap::Pause, Gap::OptionalStop, Gap::Continue, Gap::Home];

fn set(world: &World, h: &mut History, gap: Gap, last: &str) {
    let between_setups = match gap {
        Gap::Pause => BetweenSetups::Pause,
        Gap::OptionalStop => BetweenSetups::OptionalStop,
        Gap::Continue | Gap::Home => BetweenSetups::Continue,
    };
    // The command refuses an option that is set already, and the pause is the default.
    if let Ok(option) = SetPostOptions::new(world, PostOptions { between_setups, ..Default::default() }) {
        h.execute(world, option);
    }
    assert_eq!(camcraft_app::setup_post_options::in_force(world).between_setups, between_setups);
    if gap == Gap::Home {
        h.execute(world, AddProgramEntry::new(world, AfterOperation::GoHome, Some(last)).expect("a trip home"));
    }
}

fn third_setup(world: &World, h: &mut History) {
    h.execute(world, CreateSetup::new(world, Some("Setup3"), Some("Setup1")).expect("a third setup"));
    h.execute(world, ActivateSetup::new(world, Some("Setup3")).expect("activate"));
}

/// A block of 100 x 60 x 20 mm in Setup1 at X0 and one in Setup3 at X300, its top at Z10, with a slot in each.
fn two_blocks(ys: [f64; 2], clear: [f64; 2]) -> (World, History) {
    let (world, mut h) = document(|w| LoadMachine::builtin(w, "VMC 3-axis").expect("the machine"));
    let size = StockShape::Box { dx: 100.0, dy: 60.0, dz: 20.0 };
    stock(&world, &mut h, size.clone(), -10.0);
    tool(&world, &mut h, SMALL);
    slot(&world, &mut h, "A", SMALL, [0.0, ys[0]], (10.0, clear[0]));
    third_setup(&world, &mut h);
    let at = Location { pos: Point3::new(300.0, 0.0, -10.0), ..Default::default() };
    h.execute(&world, SetStock::new(&world, size, at).expect("its own block"));
    slot(&world, &mut h, "B", SMALL, [300.0, ys[1]], (10.0, clear[1]));
    (world, h)
}

fn posted(world: &World) -> Result<String, String> {
    posting::post_setup_unwritten(world).map(|p| p.program).map_err(|e| e.to_string())
}

/// Setup3 cuts at X25, and the tool comes from the slot of Setup1 at X300. The jaw at X170 is in that way and
/// far from each cut of Setup3.
#[test]
fn a_jaw_in_the_way_from_the_last_cut_of_another_setup_asks() {
    let mut bad = Vec::new();
    for gap in GAPS {
        // LinuxCNC writes no trip home.
        let post = if gap == Gap::Home { "Mach4" } else { "LinuxCNC" };
        let (world, mut h) = after_setup1(post, false, 300.0, 170.0);
        set(&world, &mut h, gap, "A");
        made(&world, &mut h);
        let asked = asking(&world);
        if asked != ["Setup1", "Setup3"] {
            bad.push(format!("{gap:?}: {asked:?}"));
            continue;
        }
        super::one_question::yes(&world, &mut h, "Setup1");
        if !posted(&world).is_err_and(|why| why.contains("'Jaw' (Setup2)") && why.contains(QUESTION)) {
            bad.push(format!("{gap:?}: posts after the yes for Setup1 only"));
        }
    }
    assert!(bad.is_empty(), "{} rows:\n{}", bad.len(), bad.join("\n"));
}

/// Each setup has its own block, so only the way between them is near the jaw at X150. The judge finds the
/// strike in the text that the post gives after the yes. Beside that way the jaw asks nothing. Centroid goes
/// on at the top of the travel after a trip home, so its question is needless: no post is read for it.
#[test]
fn a_jaw_between_two_blocks_asks_where_the_posted_text_goes_through_it() {
    let mut bad = Vec::new();
    for gap in GAPS {
        let posts: &[&str] = if gap == Gap::Home { &["Mach4", "Centroid"] } else { &["LinuxCNC", "Fanuc", "Mach3", "Grbl 1.1"] };
        for name in posts {
            for (y, asks) in [(0.0, &["Setup3"][..]), (200.0, &[][..])] {
                let (world, mut h) = two_blocks([0.0, 0.0], [30.0, 30.0]);
                select(&world, &mut h, name);
                set(&world, &mut h, gap, "A");
                body(&world, &mut h, "Jaw", (150.0, y), (20.0, 60.0), (-10.0, 60.0));
                made(&world, &mut h);
                let asked = asking(&world);
                if asked != asks {
                    bad.push(format!("{name}, {gap:?}, jaw at Y{y}: asks {asked:?}"));
                }
                asked.iter().for_each(|s| super::one_question::yes(&world, &mut h, s));
                let text = posted(&world).unwrap_or_else(|why| panic!("{name}, {gap:?}, jaw at Y{y}: {why}"));
                let through = strikes(&world, &format!("T1 M6\n{}", in_iso(name, &text)));
                if through != Some(y == 0.0 && *name != "Centroid") {
                    bad.push(format!("{name}, {gap:?}, jaw at Y{y}: the judge says {through:?}"));
                }
            }
        }
    }
    assert!(bad.is_empty(), "{} rows:\n{}", bad.len(), bad.join("\n"));
}

/// A wire machine goes from one plate to the next one with no wire, and its heads go along.
#[test]
fn a_jaw_between_two_plates_of_a_wire_machine_asks() {
    for gap in [Gap::Pause, Gap::OptionalStop, Gap::Continue] {
        let (world, mut h) = wire([0.0, 1000.0]);
        third_setup(&world, &mut h);
        let at = Location { pos: Point3::new(1000.0, 0.0, 0.0), ..Default::default() };
        h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 100.0, dy: 60.0, dz: 20.0 }, at).expect("its own plate"));
        h.execute(&world, SetOperationSetup::new(&world, "Cut right", Some("Setup3")).expect("the setup"));
        set(&world, &mut h, gap, "Cut left");
        body(&world, &mut h, "Jaw", (500.0, 0.0), (10.0, 60.0), (-10.0, 60.0));
        made(&world, &mut h);
        assert_eq!(asking(&world), ["Setup3"], "{gap:?}");
    }
}

/// [no question, asks], through a jaw and clear; and the jobs that go through one with no question.
#[derive(Default)]
struct Counts {
    through: [usize; 2],
    clear: [usize; 2],
    wrong: Vec<String>,
}

/// One job of two blocks, with jaws between and about them, one after the other.
fn read(seed: u64, all: &mut Counts) {
    const JAWS: usize = 5;
    const MILLS: [&str; 7] = ["LinuxCNC", "Fanuc", "Mach3", "Grbl 1.1", "Mach4", "Haas", "Tormach PathPilot"];
    let mut r = Random(seed);
    let gap = GAPS[r.below(GAPS.len())];
    let name = if gap == Gap::Home { ["Mach4", "Centroid", "Fanuc"][r.below(3)] } else { MILLS[r.below(MILLS.len())] };
    let (ys, high) = ([r.from(-25.0, 25.0), r.from(-25.0, 25.0)], [r.from(18.0, 50.0), r.from(18.0, 50.0)]);
    let (world, mut h) = two_blocks(ys, high);
    select(&world, &mut h, name);
    set(&world, &mut h, gap, "A");
    if r.below(4) == 0 && ["LinuxCNC", "Mach4", "Mach3", "Tormach PathPilot"].contains(&name) {
        by_hand(&world, SMALL);
    }
    made(&world, &mut h);
    let text = posted(&world).unwrap_or_else(|why| panic!("{seed}: {name}, {gap:?}: no program with no jaw: {why}"));
    let text = format!("T1 M6\n{}", in_iso(name, &text));
    for _ in 0..JAWS {
        let (x, y, top) = (r.from(-90.0, 390.0), r.from(-90.0, 90.0), r.from(5.0, 90.0));
        let size = (r.from(4.0, 40.0), r.from(4.0, 40.0));
        body(&world, &mut h, "Jaw", (x, y), size, (-10.0, top));
        let asks = match posted(&world) {
            Ok(_) => false,
            Err(why) if why.contains(QUESTION) => true,
            Err(why) => panic!("{seed}: {name}, {gap:?}: another refusal: {why}"),
        };
        match strikes(&world, &text) {
            Some(true) => all.through[usize::from(asks)] += 1,
            Some(false) => all.clear[usize::from(asks)] += 1,
            None => {}
        }
        if !asks && strikes(&world, &text) == Some(true) {
            all.wrong.push(format!("{seed}: {name}, {gap:?}, slots at Y {ys:.2?}, clearance {high:.2?}; jaw at {x:.2} {y:.2}, {size:.2?}, top {top:.2}"));
        }
        h.execute(&world, DeleteEntity::new(&world, "Jaw").expect("no jaw"));
    }
}

/// No program of random jobs goes through a jaw with no question. `CAMCRAFT_RANDOM_JOBS` sets how many, as in
/// `random_jobs`.
#[test]
fn no_random_job_goes_through_a_jaw_between_two_setups_with_no_question() {
    let jobs: u64 = std::env::var("CAMCRAFT_RANDOM_JOBS").ok().and_then(|n| n.parse().ok()).unwrap_or(40) / 2;
    const LANES: u64 = 4;
    let lane = |k: u64| {
        let mut all = Counts::default();
        (0..jobs).filter(|i| i % LANES == k).for_each(|i| read(10_402_900 + i * 7919, &mut all));
        all
    };
    let mut all = Counts::default();
    std::thread::scope(|s| {
        let lanes: Vec<_> = (0..LANES).map(|k| s.spawn(move || lane(k))).collect();
        for one in lanes {
            let one = one.join().expect("a lane");
            (0..2).for_each(|i| all.through[i] += one.through[i]);
            (0..2).for_each(|i| all.clear[i] += one.clear[i]);
            all.wrong.extend(one.wrong);
        }
    });
    println!("{jobs} jobs; [no question, asks]: through a jaw {:?}, clear {:?}", all.through, all.clear);
    assert!(all.through[1] > 0 && all.clear[0] > 0, "the jobs say something: {:?}, {:?}", all.through, all.clear);
    assert!(all.wrong.is_empty(), "{} go through a jaw with no question:\n{}", all.wrong.len(), all.wrong.join("\n"));
}

/// Three setups on two blocks, at X0 and X300: the jaw between the blocks asks for the setup that the way
/// goes to, if the program goes over it before the second setup that cuts or before the third one.
#[test]
fn a_jaw_in_a_program_of_three_setups_asks_for_the_setup_that_the_way_goes_to() {
    let size = || StockShape::Box { dx: 100.0, dy: 60.0, dz: 20.0 };
    let mut bad = Vec::new();
    for gap in [Gap::Pause, Gap::OptionalStop, Gap::Continue] {
        for (blocks, asks) in [([300.0, 300.0], "Setup3"), ([0.0, 300.0], "Setup4")] {
            let (world, mut h) = document(|w| LoadMachine::builtin(w, "VMC 3-axis").expect("the machine"));
            stock(&world, &mut h, size(), -10.0);
            tool(&world, &mut h, SMALL);
            slot(&world, &mut h, "A", SMALL, [0.0, 0.0], (10.0, 30.0));
            for (setup, op, x) in [("Setup3", "B", blocks[0]), ("Setup4", "C", blocks[1])] {
                h.execute(&world, CreateSetup::new(&world, Some(setup), Some("Setup1")).expect("one more setup"));
                h.execute(&world, ActivateSetup::new(&world, Some(setup)).expect("activate"));
                let at = Location { pos: Point3::new(x, 0.0, -10.0), ..Default::default() };
                h.execute(&world, SetStock::new(&world, size(), at).expect("its block"));
                slot(&world, &mut h, op, SMALL, [x, 15.0], (10.0, 30.0));
            }
            select(&world, &mut h, "LinuxCNC");
            set(&world, &mut h, gap, "A");
            body(&world, &mut h, "Jaw", (150.0, 0.0), (20.0, 60.0), (-10.0, 60.0));
            made(&world, &mut h);
            let asked = asking(&world);
            asked.iter().for_each(|s| super::one_question::yes(&world, &mut h, s));
            let text = posted(&world).unwrap_or_else(|why| panic!("{gap:?}, {asks}: {why}"));
            let through = strikes(&world, &format!("T1 M6\n{text}"));
            if asked != [asks] || through != Some(true) {
                bad.push(format!("{gap:?}, {asks}: asks {asked:?}, the judge says {through:?}"));
            }
        }
    }
    assert!(bad.is_empty(), "{} rows:\n{}", bad.len(), bad.join("\n"));
}

/// The next setup cuts with another tool, so a tool change comes at the gap. The change can leave X and Y
/// where they are, so the jaw in the way asks as with one tool, and one beside the way does not.
#[test]
fn a_jaw_between_two_blocks_asks_with_a_tool_change_at_the_gap() {
    let mut bad = Vec::new();
    for gap in GAPS {
        let posts: &[&str] = if gap == Gap::Home { &["Mach4"] } else { &["LinuxCNC", "Fanuc", "Mach3", "Grbl 1.1"] };
        for name in posts {
            for (y, asks) in [(0.0, &["Setup3"][..]), (200.0, &[][..])] {
                let (world, mut h) = two_blocks([0.0, 0.0], [30.0, 30.0]);
                h.execute(&world, DeleteEntity::new(&world, "B").expect("no slot with the first tool"));
                tool(&world, &mut h, LARGE);
                slot(&world, &mut h, "B", LARGE, [300.0, 0.0], (10.0, 30.0));
                select(&world, &mut h, name);
                set(&world, &mut h, gap, "A");
                body(&world, &mut h, "Jaw", (150.0, y), (20.0, 60.0), (-10.0, 60.0));
                made(&world, &mut h);
                let asked = asking(&world);
                if asked != asks {
                    bad.push(format!("{name}, {gap:?}, jaw at Y{y}: asks {asked:?}"));
                }
            }
        }
    }
    assert!(bad.is_empty(), "{} rows:\n{}", bad.len(), bad.join("\n"));
}
