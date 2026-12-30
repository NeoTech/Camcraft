//! #9295: the Drill operation's stated chip-break retract (cycle Peck, and Auto where it pecks).
//! None stated is the operation it was: the same file, the same G73 program. A stated retract is
//! the hop of the generated chain, and every shipped mill post writes that hole as plain moves,
//! so the program makes the stated hop on each control. A value that makes no chain is refused
//! by name when the command is made; the file steps to its own version only when a retract is
//! stated, reads back byte for byte, and the edit rides the command history.
//!
//! Gate map (#9295): covers camcraft_app::operation (generate, types::chip_break, types::sane,
//! params::holes), camcraft_app::project (chip_break_version, entity, params_impl),
//! camcraft_app::posting, camcraft_motion::drilling (chip_break, cycle), camcraft_cl::cl
//! (chip_break, plain_hole, text), camcraft_post::post::deep_chain, camcraft_app::lathe_voice,
//! assets/posts/*.cps.
//!
//! Provenance: our own fixtures (common::solid_part); the chip-break peck of the public RS-274
//! vocabulary (G73). No vendor material.

mod common;
mod cross_support;
#[path = "chip_break_9295/coaxial.rs"]
mod coaxial;
#[path = "chip_break_9295/entry.rs"]
mod entry;
#[path = "chip_break_9295/entry_machine.rs"]
mod entry_machine;
#[path = "chip_break_9295/grid.rs"]
mod grid;
#[path = "../../post/tests/script_cycles/hole_reader.rs"]
mod hole_reader;
#[path = "chip_break_9295/mixed.rs"]
mod mixed;
#[path = "chip_break_9295/stored.rs"]
mod stored;

use camcraft_app::cl::{ChipBreak, CycleKind, MoveKind, Toolpath};
use camcraft_app::commands::{CreateOperation, EditOperationParams, History, LoadMachine};
use camcraft_app::drilling::CycleChoice;
use camcraft_app::machine::Machine;
use camcraft_app::model;
use camcraft_app::operation::{OpParams, OpStatus, SrcRef};
use camcraft_app::project;
use camcraft_app::units::{self, Unit};
use flecs_ecs::prelude::World;
use grid::{params, post, posts, world_of, Job};

const R: f64 = 12.0;
const BOTTOM: f64 = 2.0;

/// The issue's hole: a 6 mm drill, R plane 12, bottom 2, peck 0.3 mm.
fn job(cycle: CycleChoice, peck: f64) -> Job {
    Job { tool: "DR-0600", dia: 6.0, thick: 10.0, r_over: 2.0, bottom: BOTTOM, cycle, peck, inch: false }
}

fn stated(j: &Job, retract: Option<f64>) -> OpParams {
    let mut p = params(j);
    if let OpParams::Drill { chip_break, .. } = &mut p {
        *chip_break = ChipBreak { retract };
    }
    p
}

fn doc(j: &Job, retract: Option<f64>) -> World {
    world_of(j, stated(j, retract), false).expect("the document generates")
}

fn path(world: &World) -> Toolpath {
    let e = model::find_by_name(world, "D1").expect("op");
    assert_eq!(camcraft_app::operation::status_of(world, &e), OpStatus::Ok);
    model::toolpath_of(world, &e).expect("cached path").path.clone()
}

/// The holes of a path as it cuts them, in program order (what `hole_reader` looks for).
fn holes_of(t: &Toolpath) -> Vec<hole_reader::Hole> {
    let mut cycles: Vec<_> = t.cycles.iter().collect();
    cycles.sort_by_key(|c| c.first_move);
    let ends = cycles.iter().skip(1).map(|c| c.first_move).chain([t.moves.len()]);
    let cuts = |from: usize, to: usize| t.moves[from..to].iter().filter(|m| m.kind != MoveKind::Rapid).map(|m| m.to.z).collect();
    cycles.iter().zip(ends).map(|(c, end)| hole_reader::Hole { xy: [c.xy.x, c.xy.y], r: c.r_z, zs: cuts(c.first_move, end) }).collect()
}

fn params_of(world: &World) -> OpParams {
    model::operation_of(world, &model::find_by_name(world, "D1").expect("op")).expect("operation").params
}

fn retract_of(world: &World) -> Option<f64> {
    match params_of(world) {
        OpParams::Drill { chip_break, .. } => chip_break.retract,
        _ => panic!("a Drill"),
    }
}

/// The Z positions of the chain from the first peck to the return to R.
fn chain_zs(peck: f64, retract: f64) -> Vec<f64> {
    let mut zs = Vec::new();
    let mut t = (R - peck).max(BOTTOM);
    loop {
        zs.push(t);
        if t <= BOTTOM + 1e-9 {
            break;
        }
        zs.push((t + retract).min(R));
        t = (t - peck).max(BOTTOM);
    }
    zs.push(R);
    zs.iter().map(|z| (z * 1000.0).round() / 1000.0).collect()
}

/// The numbers that follow a `Z` in the program text.
fn z_words(text: &str) -> Vec<f64> {
    let b = text.as_bytes();
    let mut out = Vec::new();
    for (i, c) in b.iter().enumerate() {
        if *c != b'Z' || (i > 0 && b[i - 1].is_ascii_alphabetic()) {
            continue;
        }
        let rest = &text[i + 1..];
        let end = rest.find(|ch: char| !(ch.is_ascii_digit() || ch == '-' || ch == '+' || ch == '.')).unwrap_or(rest.len());
        if let Ok(v) = rest[..end].parse::<f64>() {
            out.push(v);
        }
    }
    out
}

fn holds_run(zs: &[f64], want: &[f64]) -> bool {
    zs.windows(want.len()).any(|w| w.iter().zip(want).all(|(z, v)| (z - v).abs() < 6e-4))
}

fn canned(program: &str) -> Vec<&str> {
    let words = ["G73", "G81", "G82", "G83", "L83"];
    let hit = |code: &str| {
        code.split_whitespace().any(|w| words.contains(&w) || w.starts_with("CYCLE8"))
            || ["CYCL DEF 20", "CYCL DEF 21", "CYCL DEF 26", "CYCL CALL"].iter().any(|c| code.contains(c))
    };
    program.lines().filter(|l| hit(l.split(['(', ';']).next().unwrap_or(""))).collect()
}

fn version(text: &str) -> u64 {
    serde_json::from_str::<serde_json::Value>(text).expect("json")["version"].as_u64().expect("version")
}

fn linuxcnc() -> String {
    posts().into_iter().find(|(s, _)| s == "linuxcnc").map(|(_, t)| t).expect("the LinuxCNC post")
}

/// The done-means of the issue: peck 0.3 mm and retract 0.2 mm make a chain whose hops are
/// 0.2 mm, and the LinuxCNC program, read back, makes those hops.
#[test]
fn the_chain_hops_the_stated_retract_and_the_linuxcnc_program_makes_those_hops() {
    let j = job(CycleChoice::Peck, 0.3);
    let world = doc(&j, Some(0.2));
    let t = path(&world);
    let c = &t.cycles[0];
    assert_eq!((c.kind, c.peck, c.chip_break.retract), (CycleKind::Peck, 0.3, Some(0.2)));
    let m = &t.moves[c.first_move..];
    let hops: Vec<f64> = m.windows(2).filter(|w| w[0].kind == MoveKind::Plunge && w[1].kind == MoveKind::Rapid && w[0].to.z > BOTTOM + 1e-9).map(|w| w[1].to.z - w[0].to.z).collect();
    assert_eq!(hops.len(), 33, "10 mm in 0.3 mm pecks");
    assert!(hops.iter().all(|h| (h - 0.2).abs() < 1e-9), "{hops:?}");
    let program = post(&world, &linuxcnc(), "done").expect("LinuxCNC posts");
    assert!(canned(&program).is_empty(), "no canned cycle: {:?}", canned(&program));
    let zs = z_words(&program);
    let first = zs.iter().position(|z| (z - 11.7).abs() < 1e-6).expect("the first peck");
    for (i, pair) in zs[first..first + 66].chunks(2).enumerate() {
        assert!((pair[0] - (R - 0.3 * (i + 1) as f64)).abs() < 1e-6 && (pair[1] - pair[0] - 0.2).abs() < 1e-6, "peck {i}: {pair:?}\n{program}");
    }
    // The same document with no retract stated: the 1 mm hop on the path, and G73 as before.
    let old = doc(&j, None);
    let hop = path(&old).moves.windows(2).filter(|w| w[0].kind == MoveKind::Plunge && w[1].kind == MoveKind::Rapid && w[0].to.z < 10.5 && w[0].to.z > BOTTOM + 1e-9).map(|w| w[1].to.z - w[0].to.z).fold(0.0, f64::max);
    assert!((hop - 1.0).abs() < 1e-9, "{hop}");
    assert!(post(&old, &linuxcnc(), "old").expect("posts").split_whitespace().any(|w| w == "G73"));
}

/// Every shipped post that posts the hole at all posts the stated retract as plain moves with
/// the stated hop, for several values and in an inch document; no post refuses it.
#[test]
fn every_shipped_post_that_drills_makes_the_stated_hop_with_plain_moves() {
    let j = job(CycleChoice::Peck, 0.5);
    let all = posts();
    let plain = [world_of(&j, params(&j), false).expect("mill"), world_of(&j, params(&j), true).expect("picomax")];
    let mut drilled = Vec::new();
    for retract in [0.2, 0.05, 1.0, 2.5] {
        let worlds = [world_of(&j, stated(&j, Some(retract)), false).expect("mill"), world_of(&j, stated(&j, Some(retract)), true).expect("picomax")];
        let want = chain_zs(0.5, retract);
        for (stem, cps) in &all {
            let which = usize::from(stem.starts_with("heidenhain"));
            let Ok(before) = post(&plain[which], cps, &format!("plain-{stem}")) else {
                assert!(post(&worlds[which], cps, &format!("s-{stem}")).is_err(), "{stem} refuses the document either way");
                continue;
            };
            let program = post(&worlds[which], cps, &format!("stated-{stem}")).unwrap_or_else(|e| panic!("{stem} refuses a stated retract of {retract}: {e}"));
            assert!(canned(&program).is_empty(), "{stem}, retract {retract}: a canned cycle: {:?}", canned(&program));
            assert!(holds_run(&z_words(&program), &want), "{stem}, retract {retract}: the program does not make the chain {want:?}\n{program}");
            if retract == 0.2 {
                drilled.push((stem.clone(), before.split_whitespace().any(|w| w == "G73")));
            }
        }
    }
    let g73: Vec<&str> = drilled.iter().filter(|(_, g)| *g).map(|(s, _)| s.as_str()).collect();
    assert_eq!(g73, ["centroid-mill", "doosan-dnm", "fanuc", "grblhal", "haas", "linuxcnc", "mach3", "mach4", "mazak", "sinumerik", "tormach"], "the posts whose canned G73 the stated retract replaces");
    assert!(drilled.len() >= 17, "{drilled:?}");
    // An inch document: the stated 0.2 mm hop, in four decimals of an inch.
    let inch = Job { inch: true, ..job(CycleChoice::Peck, 0.5) };
    let world = world_of(&inch, stated(&inch, Some(0.2)), false).expect("inch");
    let program = post(&world, &linuxcnc(), "inch").expect("posts");
    let want: Vec<f64> = chain_zs(0.5, 0.2).iter().map(|z| z / 25.4).collect();
    let zs = z_words(&program);
    assert!(canned(&program).is_empty() && zs.windows(want.len()).any(|w| w.iter().zip(&want).all(|(z, v)| (z - v).abs() < 6e-5)), "{program}");
}

fn refusal(world: &World, p: OpParams) -> String {
    match CreateOperation::new(world, "X", "DR-0600", SrcRef::Entity("plate".into()), p) {
        Err(e) => format!("{e:?}"),
        Ok(_) => panic!("the command must refuse"),
    }
}

#[test]
fn a_retract_that_makes_no_chain_is_refused_by_name_when_the_command_is_made() {
    let j = job(CycleChoice::Peck, 0.3);
    let world = doc(&j, None);
    let bad = |v: f64| refusal(&world, stated(&j, Some(v)));
    assert!(bad(0.0).contains("chip-break retract 0.000 mm must be above zero"), "{}", bad(0.0));
    assert!(bad(-0.2).contains("must be above zero"));
    assert!(bad(f64::NAN).contains("finite") || bad(f64::NAN).contains("sane"), "{}", bad(f64::NAN));
    assert!(bad(0.0005).contains("chip-break retract 0.000500 mm is under the posted resolution 0.001 mm"), "{}", bad(0.0005));
    for cycle in [CycleChoice::Drill, CycleChoice::Deep, CycleChoice::Spot] {
        let other = job(cycle, 0.3);
        let why = refusal(&world, stated(&other, Some(0.2)));
        assert!(why.contains("a chip-break retract needs cycle Peck or Auto: clear it before changing the cycle"), "{cycle:?}: {why}");
    }
    // An edit away from Peck with the retract stated is refused, and the value stays.
    let stated_doc = doc(&j, Some(0.2));
    let away = stated(&job(CycleChoice::Drill, 0.3), Some(0.2));
    assert!(format!("{:?}", EditOperationParams::new(&stated_doc, "D1", away).err()).contains("needs cycle Peck or Auto"));
    assert_eq!(retract_of(&stated_doc), Some(0.2));
    // The generator's door, at the hole: a retract of the whole travel (R 12, bottom 2) is the Deep cycle.
    let why = world_of(&j, stated(&j, Some(10.0)), false).expect_err("too long");
    assert!(why.contains("hole 1: chip-break retract 10.000 mm is not less than the travel from the R plane to the hole bottom (10.000 mm)"), "{why}");
    // The same in an inch document: no bare millimetres.
    units::set(&world, Unit::Inches);
    assert!(bad(0.002).contains("is under the posted resolution 0.00010 in") && !bad(0.002).contains(" mm"), "{}", bad(0.002));
    assert!(bad(-2.54).contains("chip-break retract -0.10000 in must be above zero"), "{}", bad(-2.54));
}

#[test]
fn a_lathe_axial_drill_with_a_stated_retract_is_refused_by_name() {
    let j = job(CycleChoice::Peck, 0.3);
    let world = doc(&j, Some(0.2));
    let mut h = History::default();
    let lathe = Machine { model: "TestBench lathe".into(), kind: Some("lathe".into()), ..Default::default() };
    h.execute(&world, LoadMachine::new(&world, "bench.mch".into(), Some(lathe)).expect("machine"));
    let why = refusal(&world, stated(&j, Some(0.2)));
    assert!(why.contains("a chip-break retract is for the mill's Z holes") && why.contains("lathe"), "{why}");
    let op = model::operation_of(&world, &model::find_by_name(&world, "D1").expect("op")).expect("operation");
    let why = camcraft_app::operation::generate(&world, &op, "").err().map(|e| e.to_string()).expect("the generator must refuse");
    assert!(why.contains("a chip-break retract is for the mill's Z holes") && why.contains("lathe"), "{why}");
}

#[test]
fn the_file_steps_only_when_a_retract_is_stated_and_reads_back_byte_for_byte() {
    let j = job(CycleChoice::Peck, 0.3);
    let world = doc(&j, None);
    let off = project::save_text(&world).expect("save");
    assert_eq!(version(&off), u64::from(project::PROJECT_VERSION), "none stated: no step");
    assert!(!off.contains("chip_break"), "no key at all when none is stated");
    let before = post(&world, &linuxcnc(), "file-off").expect("posts");
    let back = camcraft_app::world::new_world();
    project::open(&back, &off).expect("open");
    assert_eq!(project::save_text(&back).expect("save again"), off);
    assert_eq!(post(&back, &linuxcnc(), "file-off-back").expect("posts"), before, "it loads and posts as before");

    // The edit rides the command history: stated, undone, stated again.
    let mut h = History::default();
    h.execute(&world, EditOperationParams::new(&world, "D1", stated(&j, Some(0.2))).expect("edit"));
    assert_eq!(retract_of(&world), Some(0.2));
    assert!(h.undo(&world));
    assert_eq!((retract_of(&world), project::save_text(&world).expect("save")), (None, off.clone()), "undo: the document it was");
    assert!(h.redo(&world));
    assert_eq!(retract_of(&world), Some(0.2));
    // The cached path is the old chain: the operation is stale, not Ok, until it is generated again.
    let e = model::find_by_name(&world, "D1").expect("op");
    assert_ne!(camcraft_app::operation::status_of(&world, &e), OpStatus::Ok, "a stated retract makes the cached path stale");

    // Stated and saved before it is generated: no cached cycle carries it, and the file steps.
    let early = project::save_text(&world).expect("save");
    assert_eq!(version(&early), u64::from(project::CHIP_BREAK_PROJECT_VERSION), "the operation alone steps the file");
    let of_op = early.matches("\"chip_break_retract\"").count();
    assert_eq!(of_op, 1, "the operation states it and the cached cycle does not");
    let back = camcraft_app::world::new_world();
    project::open(&back, &early).expect("open");
    assert_eq!((retract_of(&back), project::save_text(&back).expect("save again")), (Some(0.2), early));

    let on_world = doc(&j, Some(0.2));
    let on = project::save_text(&on_world).expect("save on");
    assert_eq!(version(&on), u64::from(project::CHIP_BREAK_PROJECT_VERSION), "a stated retract steps the file");
    assert!(on.matches("\"chip_break_retract\":0.2").count() + on.matches("\"chip_break_retract\": 0.2").count() >= 2, "the operation and its cached cycle");
    let back = camcraft_app::world::new_world();
    project::open(&back, &on).expect("open");
    assert_eq!(project::save_text(&back).expect("save again"), on, "byte-identical round trip");
    assert_eq!(retract_of(&back), Some(0.2));
    assert_eq!(post(&back, &linuxcnc(), "file-on-back").expect("posts"), post(&on_world, &linuxcnc(), "file-on").expect("posts"));
    // A reader that does not know the step refuses the file by its version.
    const { assert!(project::CHIP_BREAK_PROJECT_VERSION > project::PROPOSED_STOCK_PROJECT_VERSION && project::NEWEST_PROJECT_VERSION >= project::CHIP_BREAK_PROJECT_VERSION) };
    let mut newer: serde_json::Value = serde_json::from_str(&on).expect("json");
    newer["version"] = (project::NEWEST_PROJECT_VERSION + 1).into();
    assert!(matches!(project::open(&camcraft_app::world::new_world(), &newer.to_string()), Err(project::ProjectError::UnsupportedVersion(_))));
    // Cleared again with the stale cache left: the cached cycle still carries it, so the file steps.
    let mut h = History::default();
    h.execute(&on_world, EditOperationParams::new(&on_world, "D1", stated(&j, None)).expect("clear"));
    assert_eq!(version(&project::save_text(&on_world).expect("save")), u64::from(project::CHIP_BREAK_PROJECT_VERSION));
}

#[test]
fn auto_states_the_retract_for_the_holes_it_pecks() {
    // 6 mm drill, 10 mm from R to the bottom: Auto pecks (up to four diameters).
    let j = job(CycleChoice::Auto, 2.0);
    let t = path(&doc(&j, Some(0.4)));
    assert_eq!((t.cycles[0].kind, t.cycles[0].chip_break.retract), (CycleKind::Peck, Some(0.4)));
    // 4 mm deep is a plain drill: the retract is read by no chain and the hole keeps its G81. Only
    // the way to the first hole is the one of a stated retract.
    let shallow = Job { bottom: 6.0, ..job(CycleChoice::Auto, 2.0) };
    let world = doc(&shallow, Some(0.4));
    assert_eq!((path(&world).cycles[0].kind, path(&world).cycles[0].chip_break), (CycleKind::Drill, ChipBreak::default()));
    let [now, before] = [&world, &doc(&shallow, None)].map(|w| post(w, &linuxcnc(), "auto-drill").expect("posts"));
    only_the_opening_is_new(&now, &before).unwrap_or_else(|e| panic!("{e}\n{now}"));
}

/// `now` is `before` with two blocks more, one after the other: the rapid over R and the rapid
/// back that open a path with a stated retract. Block numbers are left out.
fn only_the_opening_is_new(now: &str, before: &str) -> Result<(), String> {
    let bare = |t: &str| -> Vec<String> {
        t.lines().map(|l| l.strip_prefix('N').unwrap_or(l).trim_start_matches(|c: char| c.is_ascii_digit()).trim_start().to_owned()).collect()
    };
    let (mut new, old) = (bare(now), bare(before));
    let at = new.iter().zip(&old).take_while(|(a, b)| a == b).count();
    if new.len() != old.len() + 2 {
        return Err(format!("{} blocks for {}", new.len(), old.len()));
    }
    let two: Vec<_> = new.drain(at..at + 2).collect();
    let rapid = |b: &String| b.contains('Z') && (b.contains("FMAX") || b.starts_with("G0") && !b.starts_with("G01"));
    (new == old && two.iter().all(rapid)).then_some(()).ok_or_else(|| format!("other blocks changed; the two are {two:?}"))
}

/// The generation stamp reads the stated retract: a changed value makes the cached path stale.
#[test]
fn the_generation_stamp_reads_the_stated_retract() {
    let j = job(CycleChoice::Peck, 0.3);
    let world = doc(&j, None);
    let stamp = |r: Option<f64>| camcraft_app::operation::current_stamp(&world, "DR-0600", &SrcRef::Entity("plate".into()), &stated(&j, r), "D1", None).expect("a stamp");
    assert_eq!(stamp(None), stamp(None));
    assert_eq!(stamp(Some(0.2)), stamp(Some(0.2)));
    assert_ne!(stamp(None), stamp(Some(1.0)), "a stated millimetre is not the unstated hop: it posts as plain moves");
    assert_ne!(stamp(Some(0.2)), stamp(Some(0.3)));
}
