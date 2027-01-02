//! #10170: random mill jobs whose program has more in it than the settings of the document say: a tool that
//! is loaded by hand, a stop that the post writes at a tool change, an option of one run, a post that is
//! named at the post, axes that the control turns, a mirrored setup, and a safe height under the top of the
//! travel. No program posts with no question while it strikes a fixture of another setup, or while it stops
//! with one in the stock. The judge reads the posted text and uses no code of the check.
//! `cargo --config "env.CAMCRAFT_RANDOM_JOBS='1600'"` reads 200 fixtures for each, and prints the counts.
//! Provenance: our own jobs, the words of RS-274 / ISO 6983, and the turn of a point about a line.
use super::between_cuts::{body, made, select};
use super::no_proof::{document, slot, stock, tool, with_a_low_safe_height};
use super::past_the_proof::{LARGE, SMALL, TURNS, by_hand, folder, stops};
use super::posted_moves::{can_strike, strikes};
use super::posted_words::in_iso;
use super::random_job::{Random, raw_stock_only};
use super::*;
use camcraft_app::commands::{ActivateSetup, CreateSetup, DeleteEntity, LoadMachine, SetPostOptions, SetPostScriptOptions, SetSetupPostOptions, SetWcsFlip, SetWcsOrigin};
use camcraft_app::machine::parse_mch;
use camcraft_app::schema::{BetweenSetups, PostOptions, PostRef, PostScriptOptions, WcsRotationOutput};
use std::path::Path;

const QUESTION: &str = "Are they all off the machine";
const FIXTURES: u64 = 5;
/// The stock: its low and its high corner.
const STOCK: ([f64; 3], [f64; 3]) = ([-50.0, -30.0, -10.0], [50.0, 30.0, 10.0]);

#[derive(Clone, Copy, Debug, PartialEq)]
enum Way {
    LoadedByHand,
    StopOfThePost,
    OptionOfOneRun,
    NamedPost,
    TurnedByTheControl,
    Mirrored,
    LowSafeHeight,
}

const WAYS: [Way; 7] = [Way::LoadedByHand, Way::StopOfThePost, Way::OptionOfOneRun, Way::NamedPost, Way::TurnedByTheControl, Way::Mirrored, Way::LowSafeHeight];

struct Job {
    world: World,
    h: History,
    post: &'static str,
    /// The turn of the axes by the control, degrees.
    turn: f64,
    clear: f64,
    said: String,
}

fn job(r: &mut Random, way: Way) -> Job {
    let mut one = |of: &[&'static str]| of[r.below(of.len())];
    let post = match way {
        Way::LoadedByHand => one(&["Tormach PathPilot", "LinuxCNC", "Mach4", "Mach3", "grblHAL", "FluidNC"]),
        Way::StopOfThePost => one(&["Grbl 1.1", "FluidNC", "TinyG"]),
        Way::OptionOfOneRun => one(&["Haas", "Fanuc", "LinuxCNC", "Tormach PathPilot"]),
        Way::NamedPost => one(&["LinuxCNC", "Fanuc", "Mach4"]),
        Way::TurnedByTheControl => one(&["Haas", "Fanuc"]),
        Way::Mirrored => one(&["LinuxCNC", "Fanuc", "Mach4", "Haas"]),
        Way::LowSafeHeight => "Haas",
    };
    let turn = if way == Way::TurnedByTheControl { r.from(-80.0, 80.0) } else { 0.0 };
    let (world, mut h) = document(|w| match way {
        Way::TurnedByTheControl => LoadMachine::new(w, "turns.mch".into(), Some(parse_mch(TURNS).expect("the machine"))).expect("load"),
        _ => LoadMachine::builtin(w, "VMC 3-axis").expect("the machine"),
    });
    stock(&world, &mut h, StockShape::Box { dx: 100.0, dy: 60.0, dz: 20.0 }, -10.0);
    tool(&world, &mut h, SMALL);
    let changes = matches!(way, Way::StopOfThePost | Way::OptionOfOneRun | Way::NamedPost);
    if changes {
        tool(&world, &mut h, LARGE);
    }
    if way == Way::TurnedByTheControl {
        let rot = camcraft_app::geometry::quat_from_euler(0.0, 0.0, turn.to_radians());
        h.execute(&world, SetWcsOrigin::for_setup(&world, Some("Setup1"), Location { pos: Point3::new(0.0, 0.0, 0.0), rot }).expect("the turned zero"));
    }
    let clear = r.from(18.0, 50.0);
    let at = [[r.from(-40.0, 40.0), r.from(-20.0, 20.0)], [r.from(-40.0, 40.0), r.from(-20.0, 20.0)]];
    slot(&world, &mut h, "A", SMALL, at[0], (10.0, clear));
    if way == Way::Mirrored {
        h.execute(&world, CreateSetup::new(&world, Some("Setup3"), Some("Setup1")).expect("a third setup"));
        h.execute(&world, ActivateSetup::new(&world, Some("Setup3")).expect("activate"));
        h.execute(&world, SetWcsFlip::for_setup(&world, Some("Setup3"), [true, false, false]).expect("the mirror"));
    }
    slot(&world, &mut h, "B", if changes { LARGE } else { SMALL }, at[1], (10.0, clear));
    select(&world, &mut h, post);
    match way {
        Way::LoadedByHand => by_hand(&world, SMALL),
        Way::Mirrored => {
            let options = PostOptions { between_setups: BetweenSetups::Continue, ..Default::default() };
            h.execute(&world, SetPostOptions::new(&world, options).expect("no pause"));
        }
        Way::TurnedByTheControl => {
            let control = PostOptions { wcs_rotation: WcsRotationOutput::Control, ..Default::default() };
            h.execute(&world, SetSetupPostOptions::new(&world, "Setup1", Some(control)).expect("its own settings"));
        }
        Way::NamedPost => {
            let stored = PostScriptOptions { by_post: [("builtin:Haas".to_owned(), stops())].into() };
            h.execute(&world, SetPostScriptOptions::new(&world, stored).expect("the option"));
        }
        Way::LowSafeHeight => with_a_low_safe_height(&world, &mut h),
        Way::StopOfThePost | Way::OptionOfOneRun => {}
    }
    raw_stock_only(&world, &mut h);
    made(&world, &mut h);
    let said = format!("{post}, slots at {at:.2?}, clearance {clear:.2}, turned by {turn:.2}");
    Job { world, h, post, turn, clear, said }
}

/// The program, by the way that this kind posts.
fn program(job: &Job, way: Way, dir: &Path) -> Result<String, String> {
    let (world, out) = (&job.world, dir.join("one.nc"));
    match way {
        Way::OptionOfOneRun => posting::post_setup_with_script_options(world, &out, Some(&stops())).map(|p| p.program),
        Way::NamedPost => {
            let text = posting::builtin_post_text("Haas").expect("the post");
            posting::post_script_for_post_with_options(world, &out, &PostRef::Named("Haas".into()), text, None).map(|p| p.program)
        }
        _ => posting::post_setup_unwritten(world).map(|p| p.program).map_err(|e| e.to_string()),
    }
}

fn stop_in(line: &str) -> bool {
    line.split(' ').any(|w| ["M0", "M00", "M1", "M01"].contains(&w))
}

/// The program in the words of the judge: with the axes of the machine, a stop that leaves the tool at an
/// unknown place, and a low safe height that is at the clearance height for one work offset.
fn judged(job: &Job, way: Way, text: &str) -> String {
    let (sin, cos) = job.turn.to_radians().sin_cos();
    let turned = |line: &str| {
        let of = |letter: char| line.split(' ').find_map(|w| w.strip_prefix(letter)?.parse::<f64>().ok());
        let pair = |a: char, b: char| of(a).zip(of(b)).map(|(x, y)| format!("{a}{:.4} {b}{:.4}", x * cos - y * sin, x * sin + y * cos));
        let rest: Vec<&str> = line.split(' ').filter(|w| !w.starts_with(['X', 'Y', 'I', 'J'])).collect();
        [Some(rest.join(" ")), pair('X', 'Y'), pair('I', 'J')].into_iter().flatten().collect::<Vec<_>>().join(" ")
    };
    let in_iso = in_iso(if way == Way::NamedPost { "Haas" } else { job.post }, text);
    let line = |l: &str| match way {
        _ if stop_in(l) => "G28".to_owned(),
        // The words for the operator: `LOAD T2`.
        _ if l.contains("LOAD T") => l.split("LOAD T").nth(1).map_or_else(String::new, |t| format!("T{} M6", t.chars().take_while(char::is_ascii_digit).collect::<String>())),
        Way::TurnedByTheControl if l.contains("G68") || l.contains("G69") => String::new(),
        Way::TurnedByTheControl if l.contains('X') && !l.contains("G28") && !l.contains("G53") && !l.starts_with('(') => turned(l),
        Way::LowSafeHeight if l.contains("G53") => if l.contains('Z') { format!("G0 Z{}", job.clear) } else { String::new() },
        _ => l.to_owned(),
    };
    // A post for a tool that is in the spindle already writes no change for it.
    format!("T1 M6\n{}", in_iso.lines().map(line).collect::<Vec<_>>().join("\n"))
}

/// [posts with no question, asks], by what the program does with the fixture.
#[derive(Default)]
struct Counts {
    strikes: [usize; 2],
    /// It stops, or can, with the fixture in the stock.
    stops: [usize; 2],
    clear: [usize; 2],
    /// The programs that stop.
    stopped: usize,
    wrong: Vec<String>,
}

fn read(seed: u64, way: Way, dir: &Path, all: &mut Counts) {
    let mut r = Random(seed);
    let mut job = job(&mut r, way);
    let text = program(&job, way, dir).unwrap_or_else(|why| panic!("{way:?} {seed}: {}: no program with no fixture: {why}", job.said));
    assert!(way != Way::TurnedByTheControl || text.contains("G68"), "the control turns the axes:\n{text}");
    let (stopped, text) = (text.lines().any(stop_in), judged(&job, way, &text));
    all.stopped += usize::from(stopped);
    for i in 0..FIXTURES {
        let far = if r.below(6) == 0 { 3000.0 } else { 0.0 };
        let half = [0; 3].map(|_| r.from(2.0, 11.0));
        let at = [far + r.from(-70.0, 70.0), r.from(-50.0, 50.0), r.from(-25.0, 50.0)];
        let name = format!("Jaw {i}");
        body(&job.world, &mut job.h, &name, (at[0], at[1]), (2.0 * half[0], 2.0 * half[1]), (at[2] - half[2], at[2] + half[2]));
        let asks = match program(&job, way, dir) {
            Ok(_) => false,
            Err(why) if why.contains(QUESTION) => true,
            Err(why) => panic!("{way:?} {seed}: {}: another refusal: {why}", job.said),
        };
        let in_stock = (0..3).all(|k| at[k] - half[k] < STOCK.1[k] && at[k] + half[k] > STOCK.0[k]);
        let hit = can_strike(&job.world, &text) || strikes(&job.world, &text) == Some(true);
        let to = if hit { &mut all.strikes } else if stopped && in_stock { &mut all.stops } else { &mut all.clear };
        to[usize::from(asks)] += 1;
        if !asks && (hit || (stopped && in_stock)) {
            all.wrong.push(format!("{way:?} {seed}: {}; the middle {at:.2?}, half {half:.2?}", job.said));
        }
        job.h.execute(&job.world, DeleteEntity::new(&job.world, &name).expect("no fixture"));
    }
}

#[test]
fn no_program_with_more_in_it_than_the_settings_say_posts_with_no_question() {
    let jobs: u64 = std::env::var("CAMCRAFT_RANDOM_JOBS").ok().and_then(|n| n.parse().ok()).unwrap_or(120);
    let each = (jobs / (8 * FIXTURES)).max(3);
    let one = |way: Way| {
        let (mut all, dir) = (Counts::default(), folder(&format!("random-{way:?}")));
        (0..each).for_each(|i| read(10_402_500 + i * 7919 + way as u64 * 104_729, way, &dir, &mut all));
        let _ = std::fs::remove_dir_all(&dir);
        all
    };
    let all: Vec<(Way, Counts)> = std::thread::scope(|s| {
        let lanes: Vec<_> = WAYS.map(|way| s.spawn(move || (way, one(way)))).into_iter().collect();
        lanes.into_iter().map(|l| l.join().expect("a lane")).collect()
    });
    println!("{} fixtures for each way; [posts with no question, asks]", each * FIXTURES);
    for (way, n) in &all {
        println!("{way:?}: strikes {:?}, stops with the fixture in the stock {:?}, clear {:?}", n.strikes, n.stops, n.clear);
    }
    for (way, n) in &all {
        assert!(n.strikes[1] > 0, "{way:?}: the jobs say something");
        // In a program with a mirrored setup each fixture asks, also a far one.
        assert_eq!(n.clear[0] > 0, *way != Way::Mirrored, "{way:?}: a far fixture");
        let must_stop = matches!(way, Way::LoadedByHand | Way::StopOfThePost | Way::OptionOfOneRun | Way::NamedPost);
        assert_eq!(n.stopped > 0, must_stop, "{way:?}: the program stops");
        assert!(n.wrong.is_empty(), "{way:?}: {} with no question:\n{}", n.wrong.len(), n.wrong.join("\n"));
    }
}
