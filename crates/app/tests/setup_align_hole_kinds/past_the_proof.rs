//! #10170: programs that have more in them than the settings of the document say: a stop that the post
//! writes by itself, an option that is given for one run, a setup with its own settings, one file for each
//! operation, and a mirrored work offset. Each one asks for the jaw of Setup2, which stands in the stock.
//! Provenance: the probes P1 to P5 of the fourth pre-read of pull request #10402, as our own jobs.
use super::between_cuts::{body, made, select};
use super::every_post::mount;
use super::no_proof::{document, slot, stock, tool};
use super::*;
use camcraft_app::commands::{ActivateSetup, CreateSetup, LoadMachine, SetPostOptions, SetPostScriptOptions, SetSetupPost, SetSetupPostOptions, SetStockSourceOnly, SetWcsFlip, SetWcsOrigin};
use camcraft_app::fixture_elsewhere::NO_ANSWER;
use camcraft_app::machine::parse_mch;
use camcraft_app::post::options::OptionValue;
use camcraft_app::probing::{ProbeDir, ProbeMode};
use camcraft_app::schema::{BetweenSetups, PostOptions, PostRef, PostScriptOptions, ToolDef, WcsRotationOutput};
use flecs_ecs::prelude::*;
use std::collections::BTreeMap;
use std::path::PathBuf;

pub(super) const SMALL: &str = "EM-0400-2FL";
pub(super) const LARGE: &str = "EM-1000-4FL";

/// What the post did with one job.
#[derive(Debug, PartialEq)]
enum Did {
    Asks,
    /// Another refusal: no program, and no question.
    Refuses(String),
    /// A program with no question, by the words of it that matter.
    Posts(Vec<String>),
}

/// The lines of a program with a stop or a turn of the axes in them. DIN blocks of a Heidenhain end with `*`.
fn telling(text: &str) -> Vec<String> {
    let word = |w: &str| matches!(w, "M0" | "M00" | "M1" | "M01" | "G68") || w.starts_with("#3006");
    text.lines().filter(|l| l.split_whitespace().any(|w| word(w.trim_end_matches('*')))).map(str::to_owned).collect()
}

fn did(posted: Result<String, String>) -> Did {
    match posted {
        Err(why) if why.contains("'Jaw' (Setup2)") && why.contains(NO_ANSWER) => Did::Asks,
        Err(why) => Did::Refuses(why),
        Ok(text) => Did::Posts(telling(&text)),
    }
}

/// Setup1 with a block of 100 x 60 x 20 mm, its top at Z10, and the two end mills.
fn block_job(machine: &str) -> (World, History) {
    let (world, mut h) = document(|w| LoadMachine::builtin(w, machine).expect("the machine"));
    stock(&world, &mut h, StockShape::Box { dx: 100.0, dy: 60.0, dz: 20.0 }, -10.0);
    tool(&world, &mut h, SMALL);
    tool(&world, &mut h, LARGE);
    (world, h)
}

/// Slot A at X-35 with T1 and slot B at X-25, both with a clearance height of 30 mm.
fn two_slots(world: &World, h: &mut History, second: &str) {
    slot(world, h, "A", SMALL, [-35.0, 0.0], (10.0, 30.0));
    slot(world, h, "B", second, [-25.0, 0.0], (10.0, 30.0));
}

/// The jaw of Setup2: X30 to X40, Y-5 to Y5, Z-5 to Z5, 50 mm and more from each slot.
fn finish(world: &World, h: &mut History) {
    body(world, h, "Jaw", (35.0, 0.0), (10.0, 10.0), (-5.0, 5.0));
    paths(world, h);
}

fn paths(world: &World, h: &mut History) {
    if let Ok(mark) = SetStockSourceOnly::new(world, true) {
        h.execute(world, mark);
    }
    made(world, h);
}

fn unwritten(world: &World) -> Result<String, String> {
    posting::post_setup_unwritten(world).map(|p| p.program).map_err(|e| e.to_string())
}

pub(super) fn by_hand(world: &World, name: &str) {
    let e = model::find_by_name(world, name).expect("the tool");
    let mut def = e.entity_view(world).try_get::<&ToolDef>(Clone::clone).expect("its sizes");
    def.tool.manual_load = true;
    e.entity_view(world).set(def);
}

/// Both tools at 3000 rpm, under the top speed of each machine here.
fn limit_speed(world: &World) {
    for name in [SMALL, LARGE] {
        let e = model::find_by_name(world, name).expect("the tool");
        let mut def = e.entity_view(world).try_get::<&ToolDef>(Clone::clone).expect("its sizes");
        def.tool.rpm = def.tool.rpm.min(3000.0);
        e.entity_view(world).set(def);
    }
}

/// A new empty folder for the files of one row.
pub(super) fn folder(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("camcraft-10402-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a folder");
    dir
}

/// Each row that did not ask.
fn silent(rows: Vec<(String, Did)>) -> Vec<String> {
    rows.iter().for_each(|(what, did)| println!("{what}: {did:?}"));
    rows.into_iter().filter(|(_, did)| *did != Did::Asks).map(|(what, did)| format!("{what}: {did:?}")).collect()
}

fn none_is_silent(rows: Vec<(String, Did)>) {
    let (all, bad) = (rows.len(), silent(rows));
    assert!(bad.is_empty(), "{} of {all} rows do not ask:\n{}", bad.len(), bad.join("\n"));
}

/// P1: the post writes a stop that no setting of the document names.
#[test]
fn a_stop_that_the_post_writes_by_itself() {
    let mut rows = Vec::new();
    for (post, machine, hand, second) in [
        ("Grbl 1.1", "VMC 3-axis", false, LARGE),
        ("FluidNC", "VMC 3-axis", false, LARGE),
        ("TinyG", "VMC 3-axis", false, LARGE),
        ("TinyG", "VMC 3-axis", false, SMALL),
        ("Heidenhain", "Fehlmann Picomax 55 (iTNC 530)", false, LARGE),
        ("Heidenhain Klartext", "Fehlmann Picomax 55 (iTNC 530)", false, LARGE),
        ("Tormach PathPilot", "VMC 3-axis", true, SMALL),
        ("LinuxCNC", "VMC 3-axis", true, SMALL),
        ("Mach4", "VMC 3-axis", true, SMALL),
        ("Mach3", "VMC 3-axis", true, SMALL),
        ("grblHAL", "VMC 3-axis", true, SMALL),
        ("FluidNC", "VMC 3-axis", true, SMALL),
    ] {
        let (world, mut h) = block_job(machine);
        two_slots(&world, &mut h, second);
        if hand {
            by_hand(&world, SMALL);
        }
        if machine != "VMC 3-axis" {
            limit_speed(&world);
        }
        mount(&world, &mut h, post);
        finish(&world, &mut h);
        rows.push((format!("{post} on {machine}, by hand {hand}, second tool {second}"), did(unwritten(&world))));
    }
    none_is_silent(rows);
}

/// P2: Setup1 measures only, Setup3 cuts in the same file, and the post stops after the measure.
#[test]
fn a_stop_of_a_probe_in_the_setup_before() {
    let mut rows = Vec::new();
    for post in ["Mazak", "Siemens 840D", "Mach4"] {
        let (world, mut h) = block_job("VMC 3-axis");
        h.execute(&world, AddTool::new(&world, "PROBE-4", camcraft_app::tools::probe_tool(4.0, 30.0)).expect("the probe"));
        let params = OpParams::Probe {
            clearance_z: Height::fixed(30.0),
            mode: ProbeMode::Face,
            dir: ProbeDir::ZNeg,
            dir_y: ProbeDir::YPos,
            target: [-35.0, 0.0, 10.0],
            radius: 0.0,
            size: [0.0, 0.0],
            approach: 5.0,
            overtravel: 1.0,
            backoff: 1.0,
            fast_feed: 300.0,
            slow_feed: 30.0,
            depth: 3.0,
            inset: 5.0,
            set_wcs: None,
            tolerance: 0.5,
        };
        h.execute(&world, CreateOperation::new(&world, "Measure", "PROBE-4", SrcRef::Stock, params).expect("the probe"));
        h.execute(&world, CreateSetup::new(&world, Some("Setup3"), Some("Setup1")).expect("a third setup"));
        h.execute(&world, ActivateSetup::new(&world, Some("Setup3")).expect("activate"));
        slot(&world, &mut h, "B", SMALL, [-25.0, 0.0], (10.0, 30.0));
        let options = PostOptions { between_setups: BetweenSetups::Continue, ..Default::default() };
        h.execute(&world, SetPostOptions::new(&world, options).expect("no pause"));
        select(&world, &mut h, post);
        finish(&world, &mut h);
        // Setup1 asks for its probe. What does Setup3 do?
        let asked = camcraft_app::fixture_elsewhere::questions(&world);
        let of: Vec<_> = asked.iter().filter_map(|q| q.setup.clone()).collect();
        let text = {
            super::one_question::yes(&world, &mut h, "Setup1");
            unwritten(&world)
        };
        println!("{post}: questions of {of:?}");
        rows.push((post.to_owned(), did(text)));
    }
    none_is_silent(rows);
}

pub(super) fn stops() -> BTreeMap<String, OptionValue> {
    BTreeMap::from([("optionalStop".to_owned(), OptionValue::Bool(true))])
}

/// P3: an option that is given for one run, and the stored one of a post that is named at the post.
#[test]
fn an_option_that_is_not_one_of_the_mounted_post() {
    let mut rows = Vec::new();
    let dir = folder("options");
    for post in ["Haas", "Fanuc", "LinuxCNC", "Tormach PathPilot"] {
        let (world, mut h) = block_job("VMC 3-axis");
        two_slots(&world, &mut h, LARGE);
        select(&world, &mut h, post);
        finish(&world, &mut h);
        let out = dir.join("one.nc");
        let run = posting::post_setup_with_script_options(&world, &out, Some(&stops())).map(|p| p.program);
        rows.push((format!("{post}, one run"), did(run)));
        let run = posting::post_mounts_with_script_options(&world, &out, Some(&stops())).map(|p| p.into_iter().map(|m| m.posted.program).collect());
        rows.push((format!("{post}, one run over the mounts"), did(run)));
    }
    let (world, mut h) = block_job("VMC 3-axis");
    two_slots(&world, &mut h, LARGE);
    select(&world, &mut h, "LinuxCNC");
    let stored = PostScriptOptions { by_post: BTreeMap::from([("builtin:Haas".to_owned(), stops())]) };
    h.execute(&world, SetPostScriptOptions::new(&world, stored).expect("the option"));
    finish(&world, &mut h);
    let named = PostRef::Named("Haas".into());
    let text = posting::builtin_post_text("Haas").expect("the post");
    let run = posting::post_script_for_post_with_options(&world, &dir.join("named.nc"), &named, text, None).map(|p| p.program);
    rows.push(("LinuxCNC mounted, Haas named with its stored option".into(), did(run)));
    let _ = std::fs::remove_dir_all(&dir);
    none_is_silent(rows);
}

/// A 3-axis mill whose control turns the axes.
pub(super) const TURNS: &str = r#"{
  "general": { "model": "EXAMPLE MILL", "vendor": "test", "kind": "mill" },
  "kinematics": { "default": { "units": { "length": "mm", "angle": "degrees" }, "parts": [
    { "id": "base", "name": "table", "type": "table", "parts": [
      { "id": "col", "name": "Z", "type": "linear", "travel": { "min": -500.0, "max": 500.0 }, "safe_retract": 0.0, "parts": [
        { "id": "sld", "name": "X", "type": "linear", "travel": { "min": -600.0, "max": 600.0 }, "parts": [
          { "id": "ram", "name": "Y", "type": "linear", "travel": { "min": -300.0, "max": 300.0 } } ] } ] },
      { "id": "head", "name": "head", "type": "head", "spindle": { "max_speed": 15000.0 }, "tool_station": { "max_tool_length": 300.0 } } ] } ] } },
  "controller": { "post": "Haas", "coordinate_rotation": true } }"#;

/// P4: Setup1 cuts, and the control turns its axes. Setup2 is active, and has other settings.
#[test]
fn a_setup_is_read_with_its_own_settings() {
    let mut rows = Vec::new();
    for post in ["Haas", "Fanuc"] {
        let (world, mut h) = document(|w| LoadMachine::new(w, "turns.mch".into(), Some(parse_mch(TURNS).expect("the machine"))).expect("load"));
        stock(&world, &mut h, StockShape::Box { dx: 100.0, dy: 60.0, dz: 20.0 }, -10.0);
        tool(&world, &mut h, SMALL);
        select(&world, &mut h, post);
        let rot = camcraft_app::geometry::quat_from_euler(0.0, 0.0, 45_f64.to_radians());
        h.execute(&world, SetWcsOrigin::for_setup(&world, Some("Setup1"), Location { pos: Point3::new(0.0, 0.0, 0.0), rot }).expect("the turned zero"));
        slot(&world, &mut h, "A", SMALL, [-35.0, 0.0], (10.0, 30.0));
        let control = PostOptions { wcs_rotation: WcsRotationOutput::Control, ..Default::default() };
        h.execute(&world, SetSetupPostOptions::new(&world, "Setup1", Some(control)).expect("its own settings"));
        finish(&world, &mut h);
        h.execute(&world, ActivateSetup::new(&world, Some("Setup2")).expect("activate"));
        rows.push((post.to_owned(), did(unwritten(&world))));
    }
    none_is_silent(rows);
}

/// P5: one file for each operation where the document says one program. Op A is over the jaw, op B is not.
#[test]
fn one_file_for_each_operation() {
    let mut rows = Vec::new();
    for post in ["LinuxCNC", "Fanuc"] {
        let (world, mut h) = block_job("VMC 3-axis");
        slot(&world, &mut h, "A", SMALL, [-35.0, 0.0], (10.0, 60.0));
        slot(&world, &mut h, "B", SMALL, [-25.0, 0.0], (10.0, 35.0));
        select(&world, &mut h, post);
        body(&world, &mut h, "Jaw", (35.0, 0.0), (10.0, 10.0), (0.0, 50.0));
        paths(&world, &mut h);
        let dir = folder("per-op");
        let files = posting::post_per_op(&world, &dir, "prog").map(|f| f.into_iter().map(|f| f.posted.program).collect::<Vec<_>>().join("\n"));
        let _ = std::fs::remove_dir_all(&dir);
        rows.push((format!("{post}, the files"), did(files)));
        rows.push((format!("{post}, the hold"), did(posting::post_hold(&world, true).map(|_| String::new()))));
    }
    none_is_silent(rows);
}

/// A slot of Setup1 at `first` and one of Setup3 at X25, in one file with no pause, and a jaw of Setup2 at `jaw`.
fn after_setup1(post: &str, mirror: bool, first: f64, jaw: f64) -> (World, History) {
    let (world, mut h) = block_job("VMC 3-axis");
    slot(&world, &mut h, "A", SMALL, [first, 0.0], (10.0, 30.0));
    h.execute(&world, CreateSetup::new(&world, Some("Setup3"), Some("Setup1")).expect("a third setup"));
    h.execute(&world, ActivateSetup::new(&world, Some("Setup3")).expect("activate"));
    if mirror {
        h.execute(&world, SetWcsFlip::for_setup(&world, Some("Setup3"), [true, false, false]).expect("the mirror"));
    }
    slot(&world, &mut h, "B", SMALL, [25.0, 0.0], (10.0, 30.0));
    let options = PostOptions { between_setups: BetweenSetups::Continue, ..Default::default() };
    h.execute(&world, SetPostOptions::new(&world, options).expect("no pause"));
    select(&world, &mut h, post);
    body(&world, &mut h, "Jaw", (jaw, 0.0), (10.0, 10.0), (-5.0, 40.0));
    paths(&world, &mut h);
    (world, h)
}

fn asking(world: &World) -> Vec<String> {
    camcraft_app::fixture_elsewhere::questions(world).into_iter().filter(|q| !q.answered).filter_map(|q| q.setup).collect()
}

/// P5: Setup3 mirrors X. The slot at X25 is posted at X-25, and the slot of Setup1 is at X35: the way from
/// one to the other goes through X0, where the jaw stands.
#[test]
fn a_mirrored_work_offset_is_another_place() {
    let mut rows = Vec::new();
    for post in ["LinuxCNC", "Fanuc"] {
        let (world, mut h) = after_setup1(post, true, 35.0, 0.0);
        // The first rapid of Setup1 asks. What does Setup3 do?
        if asking(&world).iter().any(|s| s == "Setup1") {
            super::one_question::yes(&world, &mut h, "Setup1");
        }
        rows.push((post.to_owned(), did(unwritten(&world))));
    }
    none_is_silent(rows);
}

/// Nobody reads where the posted place of a mirrored setup is, so the distance of a jaw is not known there.
#[test]
fn a_far_jaw_asks_only_in_a_program_with_a_mirrored_setup() {
    for (mirror, asks) in [(false, &[][..]), (true, &["Setup1", "Setup3"][..])] {
        let (world, _h) = after_setup1("LinuxCNC", mirror, 35.0, 3000.0);
        assert_eq!(asking(&world), asks, "mirrored {mirror}");
    }
}

/// Setup3 cuts at X25, and the tool comes from the slot of Setup1 at X300. The jaw at X170 is in that way and
/// far from each cut of Setup3.
#[test]
fn a_jaw_in_the_way_from_the_last_cut_of_another_setup_asks() {
    let (world, mut h) = after_setup1("LinuxCNC", false, 300.0, 170.0);
    assert_eq!(asking(&world), ["Setup1", "Setup3"]);
    super::one_question::yes(&world, &mut h, "Setup1");
    assert_eq!(did(unwritten(&world)), Did::Asks);
}

/// The same way, but each setup has its own post, so it is in no mounted program: Setup3 starts a file of its
/// own. One script for both setups writes it, and is held for itself.
#[test]
fn a_script_that_reaches_a_jaw_which_the_mounted_posts_do_not_is_held_for_itself() {
    let (world, mut h) = after_setup1("LinuxCNC", false, 300.0, 170.0);
    h.execute(&world, SetSetupPost::new(&world, "Setup3", Some(PostRef::Named("Fanuc".into()))).expect("its own post"));
    paths(&world, &mut h);
    assert_eq!(asking(&world), ["Setup1"]);
    super::one_question::yes(&world, &mut h, "Setup1");
    let dir = folder("one-script");
    let one = posting::post_script(&world, &dir.join("one.nc"), posting::builtin_post_text("LinuxCNC").expect("the post")).map(|_| ());
    let _ = std::fs::remove_dir_all(&dir);
    assert!(one.as_ref().is_err_and(|why| why.contains("where Setup3 cuts, or close to it: 'Jaw' (Setup2)") && why.contains("select that post first")), "{one:?}");
}
