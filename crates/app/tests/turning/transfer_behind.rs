//! #7357 (pre-reads of heads caba8890 and 5af62a70): a transfer reads the block and the operations
//! of the giving setup only. A setup ahead of Main left a workpiece in the same chuck, and Main,
//! with a block of its own, gives the part to Sub: refused by name, also when the program was at
//! another spindle in between.
//!
//! Expected values come from the inputs: Main has a bar of 12 mm. The setup ahead of it has that
//! bar, or one of 20 mm in the same place.
//!
//! Provenance: our own tests; the fixture is that of `transfer_carry.rs`.
//!
//! Gate map (#4599): covers camcraft_app::transfer_carry (behind), camcraft_app::operation::standing_path
//! (a return to a chuck), camcraft_app::operation::job (setup_probe_aim).
//! Lane shape: all tests here run in seconds.

use camcraft_app::commands::{AddTool, SetSetupMachine, SetSetupProbeWorkOffset, SetSetupStockSource, operation::ReorderSetup};
use camcraft_app::setup_stock::{self, StockSource};
use camcraft_app::stock::StockShape;

use super::*;

const STILL: &str = "still stands in the same chuck";
/// What the hand-over order says of a chuck that is not empty.
const HOLDS: &str = "still holds";

/// What a setup ahead of Main does.
#[derive(Clone, Copy, PartialEq)]
enum Does {
    Nothing,
    PartsOff,
    /// Hands its whole part to the setup behind it.
    Gives,
}
use Does::{Gives, Nothing, PartsOff};

/// The setups `ahead` of Main and Sub (work spindle, diameter of its own bar, work). A spindle
/// `x@other` is spindle `x` of a second machine of the same kind. Then T1 in
/// Main, and F1 in Sub: what the program gate says of T1, and F1's refusal.
fn said(ahead: &[(&str, f64, Does)]) -> (Vec<String>, Result<(), String>) {
    said_with(ahead, false)
}

/// [`said`], with the own stock of Main from a model of its bar when `model`.
fn said_with(ahead: &[(&str, f64, Does)], model: bool) -> (Vec<String>, Result<(), String>) {
    let (world, mut h) = carry_world(true, sub_lathe());
    let name = |i: usize| format!("Ahead{i}");
    for (i, (spindle, diameter, _)) in ahead.iter().enumerate() {
        let s = name(i);
        h.execute(&world, CreateSetup::new(&world, Some(&s), None).expect("a setup"));
        h.execute(&world, SetSetupSpindle::new(&world, &s, spindle.split('@').next().map(Into::into)).expect("its spindle"));
        if setup_stock::effective(&world, &s) != Some(StockSource::Own) {
            h.execute(&world, SetSetupStockSource::new(&world, &s, StockSource::Own).expect("its own stock"));
        }
        if i > 0 {
            h.execute(&world, SetSetupWorkOffset::new(&world, &s, Some(2)).expect("its own part zero"));
        }
        h.execute(&world, ReorderSetup::new(&world, &s, i).expect("ahead of Main"));
        h.execute(&world, ActivateSetup::new(&world, Some(&s)).expect("activate it"));
        let at = Location { pos: Point3::new(0.0, 0.0, -16.0), ..Location::default() };
        h.execute(&world, SetStock::new(&world, StockShape::Cylinder { diameter: *diameter, height: 44.0 }, at).expect("its bar"));
    }
    if model {
        own_model(&world, &mut h, "Main");
    }
    for (i, (_, _, does)) in ahead.iter().enumerate() {
        let params = match does {
            Nothing => continue,
            PartsOff => parting(),
            Gives => OpParams::Transfer(TransferOp { to_setup: name(i + 1), part_off: None, ..transfer() }),
        };
        h.execute(&world, ActivateSetup::new(&world, Some(&name(i))).expect("activate it"));
        let op = format!("P{i}");
        h.execute(&world, CreateOperation::new(&world, &op, BLADE, SrcRef::Entity("part".into()), params).expect("its work"));
        h.execute(&world, GenerateOperation::new(&world, &op).expect("its work generates"));
    }
    for (i, _) in ahead.iter().enumerate().filter(|(_, (spindle, ..))| spindle.ends_with("@other")) {
        let other = Some(("other.mch".to_owned(), Some(sub_lathe())));
        h.execute(&world, SetSetupMachine::new(&world, &name(i), other).expect("its own machine"));
    }
    h.execute(&world, ActivateSetup::new(&world, Some("Main")).expect("activate Main"));
    assert_eq!(setup_stock::effective(&world, "Main"), Some(StockSource::Own), "Main keeps its own bar");
    hand_over(&world, &mut h, transfer());
    let all = camcraft_app::machine::check_document(&world, &sub_lathe()).expect("checks").problems;
    (all.into_iter().filter(|p| p.starts_with("T1") && (p.contains(STILL) || p.contains(HOLDS))).collect(), face_in_sub(&world, &mut h))
}

/// The own stock of `setup` is a model: a rod in the place of the bar of 12 mm, inside it.
fn own_model(world: &World, h: &mut History, setup: &str) {
    if model::find_by_name(world, "blank").is_none() {
        h.execute(world, ImportModel::from_mesh("blank", rod_mesh(-16.0, FAR_END)));
    }
    h.execute(world, ActivateSetup::new(world, Some(setup)).expect("activate it"));
    h.execute(world, SetStock::new(world, StockShape::FromModel { source: "blank".into() }, Location::default()).expect("its model"));
}

/// T1 and F1 are refused, and the text names Main and the first setup.
fn refused_for_the_first(ahead: &[(&str, f64, Does)]) {
    refused_with(ahead, false);
}

fn refused_with(ahead: &[(&str, f64, Does)], model: bool) {
    let (gate, f1) = said_with(ahead, model);
    assert!(gate.len() == 1 && gate[0].contains("setup 'Main'") && gate[0].contains("setup 'Ahead0'"), "{gate:?}");
    assert!(f1.as_ref().is_err_and(|e| e.contains(STILL)), "{f1:?}");
}

#[test]
fn a_smaller_block_in_the_chuck_of_a_bar_is_not_handed_over() {
    refused_for_the_first(&[("main", 20.0, Nothing)]);
}

#[test]
fn a_cut_of_the_setup_before_in_the_same_chuck_is_not_left_out() {
    refused_for_the_first(&[("main", 12.0, PartsOff)]);
}

/// A setup on another spindle does not open the chuck of Main.
#[test]
fn a_setup_on_another_spindle_in_between_does_not_hide_the_bar() {
    refused_for_the_first(&[("main", 20.0, Nothing), ("aux", 12.0, Nothing)]);
    refused_for_the_first(&[("main", 12.0, PartsOff), ("aux", 12.0, PartsOff)]);
    refused_for_the_first(&[("main", 20.0, Nothing), ("sub", 12.0, Nothing)]);
}

/// Nor does a setup on another machine: the file of this machine runs its own setups in a row.
#[test]
fn a_setup_on_another_machine_in_between_does_not_hide_the_bar() {
    refused_for_the_first(&[("main", 20.0, Nothing), ("main@other", 12.0, Nothing)]);
    refused_for_the_first(&[("main", 12.0, PartsOff), ("sub@other", 12.0, PartsOff)]);
}

/// The control: work on another machine is in no chuck of this one, also with the same spindle name.
#[test]
fn a_workpiece_on_another_machine_does_not_hold_the_transfer() {
    for ahead in [("main@other", 20.0, PartsOff), ("sub@other", 12.0, PartsOff)] {
        let (gate, f1) = said(&[ahead]);
        assert!(gate.is_empty() && f1.is_ok(), "{}: {gate:?} {f1:?}", ahead.0);
    }
}

/// The control: the same bar with no cut in it, and a cut in the chuck of another spindle.
#[test]
fn an_idle_setup_or_another_spindle_before_it_does_not_hold_the_transfer() {
    for ahead in [("main", 12.0, Nothing), ("aux", 12.0, PartsOff)] {
        let (gate, f1) = said(&[ahead]);
        assert!(gate.is_empty() && f1.is_ok(), "{}: {gate:?} {f1:?}", ahead.0);
    }
}

/// The control: the same model in the chuck and in Main.
#[test]
fn the_same_model_in_an_idle_setup_before_it_does_not_hold_the_transfer() {
    let (world, mut h) = carry_world(true, sub_lathe());
    own_model(&world, &mut h, "Main");
    h.execute(&world, CreateSetup::new(&world, Some("First"), None).expect("a setup"));
    h.execute(&world, SetSetupSpindle::new(&world, "First", Some("main".into())).expect("its spindle"));
    h.execute(&world, SetSetupStockSource::new(&world, "First", StockSource::Own).expect("its own stock"));
    h.execute(&world, ReorderSetup::new(&world, "First", 0).expect("ahead of Main"));
    own_model(&world, &mut h, "First");
    h.execute(&world, ActivateSetup::new(&world, Some("Main")).expect("activate Main"));
    hand_over(&world, &mut h, transfer());
    let all = camcraft_app::machine::check_document(&world, &sub_lathe()).expect("checks").problems;
    assert!(!all.iter().any(|p| p.contains(STILL)), "{all:?}");
}

/// The control: the chuck of Main gave its whole part away, so the bar of Main is a new one.
#[test]
fn a_chuck_that_gave_its_whole_part_away_takes_a_new_bar() {
    let (gate, f1) = said(&[("main", 20.0, Gives), ("sub", 12.0, Nothing)]);
    // The chuck of Sub is a different matter: it has the part of P0, and the order says so.
    assert!(gate.len() == 1 && gate[0].contains("'sub' still holds the part"), "{gate:?}");
    assert!(!f1.as_ref().is_err_and(|e| e.contains(STILL)), "{f1:?}");
}

/// A model inside the bar is not the bar: what stands round it is not in the hand-over.
#[test]
fn a_model_inside_the_bar_of_the_chuck_is_not_handed_over() {
    refused_with(&[("main", 20.0, Nothing)], true);
    refused_with(&[("main", 20.0, Nothing), ("aux", 12.0, Nothing)], true);
}

/// Main has the bar and no work, Sub and Mid are on other spindles, and Third comes back to the
/// chuck of Main with a model inside that bar as its own stock: what the gate says of `op` there.
fn back_to_main(op: OpParams, tool: &str) -> Vec<String> {
    let (world, mut h) = carry_world(true, Machine { kind: Some("mill-turn".to_owned()), ..sub_lathe() });
    for (name, spindle) in [("Mid", "aux"), ("Third", "main")] {
        h.execute(&world, CreateSetup::new(&world, Some(name), None).expect("a setup"));
        h.execute(&world, SetSetupSpindle::new(&world, name, Some(spindle.into())).expect("its spindle"));
        if setup_stock::effective(&world, name) != Some(StockSource::Own) {
            h.execute(&world, SetSetupStockSource::new(&world, name, StockSource::Own).expect("its own stock"));
        }
    }
    own_model(&world, &mut h, "Third");
    h.execute(&world, CreateOperation::new(&world, "M3", tool, SrcRef::Entity("part".into()), op).expect("M3"));
    h.execute(&world, GenerateOperation::new(&world, "M3").expect("M3 generates"));
    let gate = camcraft_app::posting::verification_gate(&world);
    gate.into_iter().filter(|p| p.contains("beside this setup's own stock")).collect()
}

#[test]
fn a_milled_setup_that_comes_back_to_a_larger_bar_is_refused_and_a_turned_one_is_not() {
    let face = OpParams::Face {
        floor_stock: 0.0, holes: Default::default(), blend_turns: false, blend_radius: None, tilt: None, stepover: 2.0,
        clearance_z: Height::fixed(60.0), cut_z: Height::fixed(FAR_END - 1.0), top_z: None, stepdown: None,
        feed: 300.0, plunge_feed: 100.0, climb: true, picks: Default::default(),
    };
    let said = back_to_main(face, MILL);
    assert!(said.len() == 1 && said[0].contains("M3") && said[0].contains("in setup 'Main'"), "{said:?}");
    let said = back_to_main(parting(), BLADE);
    assert!(said.is_empty(), "{said:?}");
}

/// Main with the bar, and Back on the chuck of Main with the same bar, on a mill-turn with a probe.
fn back_with_a_probe(work: &dyn Fn(&World, &mut History)) -> (World, History) {
    let (world, mut h) = carry_world(true, Machine { kind: Some("mill-turn".to_owned()), ..sub_lathe() });
    let probe = camcraft_app::tools::catalog().into_iter().find(|(_, t)| t.kind == camcraft_app::tools::ToolKind::Probe);
    h.execute(&world, AddTool::new(&world, "PROBE-6", probe.expect("a catalog probe").1).expect("probe"));
    work(&world, &mut h);
    h.execute(&world, CreateSetup::new(&world, Some("Back"), None).expect("a setup"));
    h.execute(&world, SetSetupSpindle::new(&world, "Back", Some("main".into())).expect("its spindle"));
    if setup_stock::effective(&world, "Back") != Some(StockSource::Own) {
        h.execute(&world, SetSetupStockSource::new(&world, "Back", StockSource::Own).expect("its own stock"));
    }
    h.execute(&world, ActivateSetup::new(&world, Some("Back")).expect("activate Back"));
    let at = Location { pos: Point3::new(0.0, 0.0, -16.0), ..Location::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Cylinder { diameter: 12.0, height: 44.0 }, at).expect("the same bar"));
    (world, h)
}

/// The probe of Back: made and generated, or its refusal.
fn probe(world: &World, h: &mut History) -> Result<(), String> {
    let on = SetSetupProbeWorkOffset::new(world, Some("Back"), true).map_err(|e| e.to_string())?;
    h.execute(world, on);
    let run = GenerateOperation::new(world, "ProbeWCS1").map_err(|e| e.to_string())?;
    h.execute(world, run);
    Ok(())
}

const UNKNOWN: &str = "the height of the stock for 'Probe work offset' is not known";

/// The bar was parted or cut before the program went to Sub: its face is not where Back has it.
#[test]
fn a_probe_that_comes_back_to_a_cut_bar_is_refused_when_it_is_made() {
    let gives = |world: &World, h: &mut History| {
        hand_over(world, h, transfer());
        face_in_sub(world, h).expect("F1 generates in Sub");
    };
    let cuts = |world: &World, h: &mut History| {
        h.execute(world, CreateOperation::new(world, "P0", BLADE, SrcRef::Entity("part".into()), parting()).expect("P0"));
        h.execute(world, GenerateOperation::new(world, "P0").expect("P0 generates"));
    };
    for work in [&gives as &dyn Fn(&World, &mut History), &cuts] {
        let (world, mut h) = back_with_a_probe(work);
        let said = probe(&world, &mut h);
        assert!(said.as_ref().is_err_and(|e| e.contains(UNKNOWN) && e.contains("setup 'Main'")), "{said:?}");
    }
}

/// The control is the uncut bar. Then a cut comes into Main, and the kept probe holds the post.
#[test]
fn a_probe_that_is_older_than_the_cut_holds_the_post() {
    let (world, mut h) = back_with_a_probe(&|_, _| {});
    probe(&world, &mut h).expect("the bar is not cut");
    let said = |world: &World| camcraft_app::posting::verification_gate(world).iter().filter(|p| p.contains(UNKNOWN)).count();
    assert_eq!(said(&world), 0);
    h.execute(&world, ActivateSetup::new(&world, Some("Main")).expect("activate Main"));
    h.execute(&world, CreateOperation::new(&world, "P0", BLADE, SrcRef::Entity("part".into()), parting()).expect("P0"));
    h.execute(&world, GenerateOperation::new(&world, "P0").expect("P0 generates"));
    assert_eq!(said(&world), 1, "{:?}", camcraft_app::posting::verification_gate(&world));
}
