//! #9295 (pre-review of #9508): a stated chip-break retract that stands where no chain reads
//! it. The commands refuse it by name; a stored operation that holds it all the same (a
//! hand-edited file, or a machine changed after the retract was stated) is refused by the
//! generator with the same words, so the stated number is never silently replaced by the
//! fixed hop of another chain. Three places: radial (cross) holes, a lathe's axial drill, and
//! a cycle other than Peck or Auto.
//!
//! Provenance: our own fixtures (cross_support's drilled bar, common::solid_part).

use super::cross_support::{bar_stock_world, cross_params, typed};
use super::{doc, job, stated};
use camcraft_app::cl::ChipBreak;
use camcraft_app::commands::{CreateOperation, EditOperationParams, GenerateOperation, History, LoadMachine};
use camcraft_app::drilling::CycleChoice;
use camcraft_app::machine::Machine;
use camcraft_app::model;
use camcraft_app::operation::{OpParams, OpStatus, SrcRef};
use camcraft_app::project;
use flecs_ecs::prelude::World;

const CROSS: &str = "a chip-break retract is for the mill's Z holes, not for radial (cross) holes: clear it";
const CYCLE: &str = "a chip-break retract needs cycle Peck or Auto: clear it before changing the cycle";

fn cross_stated(retract: Option<f64>) -> OpParams {
    let mut p = cross_params(typed(), None);
    if let OpParams::Drill { cycle, peck, chip_break, .. } = &mut p {
        *cycle = CycleChoice::Peck;
        *peck = 1.0;
        *chip_break = ChipBreak { retract };
    }
    p
}

/// The saved text of `world` with the Drill operation's stored parameters edited by `edit`,
/// at the file version that carries the retract.
fn hand_edited(world: &World, edit: impl Fn(&mut serde_json::Value)) -> String {
    let mut d: serde_json::Value = serde_json::from_str(&project::save_text(world).expect("save")).expect("json");
    d["version"] = u64::from(project::CHIP_BREAK_PROJECT_VERSION).into();
    let mut found = 0;
    for e in d["entities"].as_array_mut().expect("entities") {
        if let Some(drill) = e.get_mut("operation").and_then(|o| o.get_mut("params")).and_then(|p| p.get_mut("drill")) {
            edit(drill);
            found += 1;
        }
    }
    assert_eq!(found, 1, "one Drill operation in the file");
    d.to_string()
}

/// Open `text` and generate the operation `name`: the generator's refusal, and the
/// operation's status after the Generate command was asked.
fn refusal_from_file(text: &str, name: &str) -> (String, OpStatus) {
    let world = camcraft_app::world::new_world();
    project::open(&world, text).expect("the file opens: the operation is kept, so that the value can be cleared");
    let e = model::find_by_name(&world, name).expect("op");
    let op = model::operation_of(&world, &e).expect("operation");
    assert!(matches!(&op.params, OpParams::Drill { chip_break, .. } if chip_break.retract == Some(0.2)), "the stored retract is read");
    let why = camcraft_app::operation::generate(&world, &op, name).err().map(|e| e.to_string()).expect("the generator must refuse");
    let mut h = History::default();
    if let Ok(cmd) = GenerateOperation::new(&world, name) {
        h.execute(&world, cmd);
    }
    (why, camcraft_app::operation::status_of(&world, &e))
}

/// The command door: radial (cross) holes with a stated retract are refused by name when the
/// operation is created and when it is edited, and the edit changes nothing.
#[test]
fn cross_holes_with_a_stated_retract_are_refused_by_name_when_the_command_is_made() {
    let (world, mut history) = bar_stock_world("mill-turn");
    let why = match CreateOperation::new(&world, "X", "DR-0400", SrcRef::Entity("bar".into()), cross_stated(Some(0.2))) {
        Err(e) => format!("{e:?}"),
        Ok(_) => panic!("the command must refuse"),
    };
    assert!(why.contains(CROSS), "{why}");
    // The same operation with no retract stated is made and generates.
    history.execute(&world, CreateOperation::new(&world, "CD1", "DR-0400", SrcRef::Entity("bar".into()), cross_stated(None)).expect("create"));
    history.execute(&world, GenerateOperation::new(&world, "CD1").expect("generate"));
    let e = model::find_by_name(&world, "CD1").expect("op");
    assert_eq!(camcraft_app::operation::status_of(&world, &e), OpStatus::Ok);
    let why = format!("{:?}", EditOperationParams::new(&world, "CD1", cross_stated(Some(0.2))).err());
    assert!(why.contains(CROSS), "{why}");
    assert!(matches!(model::operation_of(&world, &e).expect("operation").params, OpParams::Drill { chip_break, .. } if !chip_break.stated()));
}

/// A hand-edited file: cross holes and a stated retract. Before the fix it generated with
/// the cross chain's own 1 mm hop and no message.
#[test]
fn a_file_with_cross_holes_and_a_stated_retract_is_refused_by_the_generator_by_name() {
    let (world, mut history) = bar_stock_world("mill-turn");
    history.execute(&world, CreateOperation::new(&world, "CD1", "DR-0400", SrcRef::Entity("bar".into()), cross_stated(None)).expect("create"));
    history.execute(&world, GenerateOperation::new(&world, "CD1").expect("generate"));
    let text = hand_edited(&world, |drill| drill["chip_break_retract"] = 0.2.into());
    let (why, status) = refusal_from_file(&text, "CD1");
    assert!(why.contains(CROSS), "{why}");
    assert_ne!(status, OpStatus::Ok, "the edited operation has no path that could be posted");
}

/// A file whose machine is a lathe and whose axial drill states a retract (the retract was
/// stated on a mill, and the machine changed after it).
#[test]
fn a_file_with_a_lathe_axial_drill_and_a_stated_retract_is_refused_by_the_generator_by_name() {
    let j = job(CycleChoice::Peck, 0.3);
    let world = doc(&j, Some(0.2));
    let mut h = History::default();
    let lathe = Machine { model: "TestBench lathe".into(), kind: Some("lathe".into()), ..Default::default() };
    h.execute(&world, LoadMachine::new(&world, "bench.mch".into(), Some(lathe)).expect("machine"));
    let text = project::save_text(&world).expect("save");
    // The path cached on the mill keeps its stamp (a machine change makes no operation
    // stale, with or without a retract); the refusal is the generator's, at the next generation.
    let (why, _) = refusal_from_file(&text, "D1");
    assert!(why.contains("a chip-break retract is for the mill's Z holes: the setup's machine is a lathe"), "{why}");
    // ... and until then the path does not reach a lathe post: refused by name at the post and
    // in `verify`. With none stated it posts there as on `main`.
    for (stem, cps) in super::posts().into_iter().filter(|(s, _)| ["fanuc-lathe", "haas-lathe", "tormach-lathe", "centroid-lathe"].contains(&s.as_str())) {
        let why = super::post(&world, &cps, &format!("lathe-{stem}")).expect_err("a mill's chain on a lathe post");
        assert!(why.contains("a chip-break retract is for the mill's Z holes: the setup's machine is a lathe") && why.contains("generate the operation again"), "{stem}: {why}");
    }
}

/// A hand-edited file: the cycle moved off Peck with the retract left in place.
#[test]
fn a_file_with_a_stated_retract_on_another_cycle_is_refused_by_the_generator_by_name() {
    let j = job(CycleChoice::Peck, 0.3);
    let world = doc(&j, Some(0.2));
    for cycle in ["drill", "deep", "spot"] {
        let text = hand_edited(&world, |drill| {
            assert_eq!(drill["cycle"], "peck", "{drill}");
            drill["cycle"] = cycle.into();
        });
        let (why, status) = refusal_from_file(&text, "D1");
        assert!(why.contains(CYCLE), "{cycle}: {why}");
        assert_ne!(status, OpStatus::Ok, "{cycle}: the edited operation has no path that could be posted");
    }
}

/// The last door of the stored parameters: a retract that is not a finite number is not
/// sane. No JSON file can carry such a number and the commands refuse it by name before they
/// ask this, so only this direct reading proves the check (mutation `sane` of the pre-review).
#[test]
fn a_retract_that_is_not_finite_is_not_sane() {
    let j = job(CycleChoice::Peck, 0.3);
    assert!(stated(&j, None).is_sane() && stated(&j, Some(0.2)).is_sane());
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert!(!stated(&j, Some(bad)).is_sane(), "{bad}");
    }
}
