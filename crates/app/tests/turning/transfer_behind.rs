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

/// T1 gives a piece to Sub, which has no operation. Third is on the chuck of Sub with a smaller
/// `block` of its own: in the hold of Sub, or in one of its own. `own`: Sub states that block too.
/// `mid`: the program is at that spindle between the two, in a setup with no work.
fn gift(kind: &str, own: bool, whole: bool, same_hold: bool, mid: Option<&str>, block: &StockShape) -> (World, History) {
    let (world, mut h) = carry_world(true, Machine { kind: Some(kind.to_owned()), ..sub_lathe() });
    let catalog = camcraft_app::tools::catalog().into_iter().find(|(_, t)| t.kind == camcraft_app::tools::ToolKind::Probe);
    h.execute(&world, AddTool::new(&world, "PROBE-6", catalog.expect("a catalog probe").1).expect("probe"));
    let t = transfer();
    hand_over(&world, &mut h, TransferOp { part_off: t.part_off.clone().filter(|_| !whole), ..t });
    if let Some(spindle) = mid {
        h.execute(&world, CreateSetup::new(&world, Some("Mid"), None).expect("a setup"));
        h.execute(&world, SetSetupSpindle::new(&world, "Mid", Some(spindle.into())).expect("its spindle"));
        if setup_stock::effective(&world, "Mid") != Some(StockSource::Own) {
            h.execute(&world, SetSetupStockSource::new(&world, "Mid", StockSource::Own).expect("its own stock"));
        }
    }
    h.execute(&world, CreateSetup::new(&world, Some("Third"), None).expect("a setup"));
    h.execute(&world, SetSetupSpindle::new(&world, "Third", Some("sub".into())).expect("its spindle"));
    h.execute(&world, SetSetupWorkOffset::new(&world, "Third", Some(2)).expect("its work offset"));
    // The pick is stored, where the rule for the holds does not give it. Else a program that skips
    // the idle Sub carries the bar of Main into Third, and F3 does not generate.
    if setup_stock::effective(&world, "Third") != Some(StockSource::Own) {
        h.execute(&world, SetSetupStockSource::new(&world, "Third", StockSource::Own).expect("its own stock"));
    }
    if same_hold {
        h.execute(&world, AlignPartToSetup::new(&world, "Third", Some(flip_at(END_B))).expect("the hold of Sub"));
    }
    for name in ["Sub", "Third"].into_iter().filter(|n| own || *n == "Third") {
        h.execute(&world, ActivateSetup::new(&world, Some(name)).expect("activate it"));
        if setup_stock::effective(&world, name) != Some(StockSource::Own) {
            h.execute(&world, SetSetupStockSource::new(&world, name, StockSource::Own).expect("its own stock"));
        }
        let at = Location { pos: Point3::new(0.0, 0.0, END_B), ..Location::default() };
        h.execute(&world, SetStock::new(&world, block.clone(), at).expect("a block"));
    }
    (world, h)
}

/// What the gate says of the part of T1, with a milled M3 in Third. And the refusal of the probe of
/// Third: with no path of its own, the probe then holds the post by its name.
fn after_a_gift(own: bool, whole: bool, same_hold: bool) -> (Vec<String>, Result<(), String>) {
    let (world, mut h) = gift("mill-turn", own, whole, same_hold, None, &StockShape::Box { dx: 6.0, dy: 6.0, dz: 30.0 });
    let face = OpParams::Face {
        floor_stock: 0.0, holes: Default::default(), blend_turns: false, blend_radius: None, tilt: None, stepover: 2.0,
        clearance_z: Height::fixed(60.0), cut_z: Height::fixed(END_B + 29.0), top_z: None, stepdown: None,
        feed: 300.0, plunge_feed: 100.0, climb: true, picks: Default::default(),
    };
    h.execute(&world, CreateOperation::new(&world, "M3", MILL, SrcRef::Stock, face).expect("M3"));
    h.execute(&world, GenerateOperation::new(&world, "M3").expect("M3 generates"));
    let gate = camcraft_app::posting::verification_gate(&world);
    let on = SetSetupProbeWorkOffset::new(&world, Some("Third"), true).expect("the probe of Third");
    h.execute(&world, on);
    let probe = GenerateOperation::new(&world, "ProbeWCS1").map(|_| ()).map_err(|e| e.to_string());
    if probe.is_err() {
        let program = camcraft_app::posting::program_ops(&world).map(|ops| ops.len());
        assert!(program.as_ref().is_err_and(|e| e.contains("ProbeWCS1")), "{program:?}");
    }
    (gate.into_iter().filter(|p| p.contains(GAVE)).collect(), probe)
}

const GAVE: &str = "the part that the transfer 'T1' gave to setup 'Sub'";

/// The piece of T1 stands in the chuck of Sub, whatever the stock of the idle Sub is.
#[test]
fn a_part_that_a_transfer_brought_is_not_the_own_block_of_a_later_setup() {
    for (own, whole) in [(true, false), (true, true), (false, true), (false, false)] {
        let (gate, probe) = after_a_gift(own, whole, true);
        assert!(gate.iter().any(|p| p.contains("M3")), "{own} {whole}: {gate:?}");
        assert!(probe.as_ref().is_err_and(|e| e.contains(GAVE) && e.contains(UNKNOWN)), "{own} {whole}: {probe:?}");
    }
}

/// The same for a turned F3, which no check of the stock beside a block judges.
#[test]
fn turning_on_a_part_that_a_transfer_brought_is_held_to_the_stock_of_that_part() {
    let bar = StockShape::Cylinder { diameter: 10.0, height: 50.0 - END_B };
    for kind in ["lathe", "mill-turn"] {
        let layouts = [(true, false, true), (true, true, true), (false, true, true), (false, false, true), (true, false, false)];
        for ((own, whole, same_hold), mid) in layouts.into_iter().flat_map(|l| [None, Some("main"), Some("aux")].map(|m| (l, m))) {
            let (world, mut h) = gift(kind, own, whole, same_hold, mid, &bar);
            h.execute(&world, CreateOperation::new(&world, "F3", INSERT, SrcRef::Entity("part".into()), facing()).expect("F3"));
            h.execute(&world, GenerateOperation::new(&world, "F3").expect("F3 generates"));
            let gate = camcraft_app::posting::verification_gate(&world);
            let said = gate.iter().filter(|p| p.contains("operation F3") && p.contains(GAVE)).count();
            assert_eq!(said, usize::from(same_hold), "{kind} {own} {whole} {same_hold} {mid:?}: {gate:?}");
        }
    }
}

/// The control: Third has another part alignment, so the chuck was opened by hand.
#[test]
fn a_new_hold_after_a_transfer_is_not_refused_for_its_part() {
    let (gate, probe) = after_a_gift(true, false, false);
    assert!(gate.is_empty() && !probe.as_ref().is_err_and(|e| e.contains(GAVE)), "{gate:?} {probe:?}");
}

/// The setup ahead of Main has no work, and the chuck has the part that P0 brought from `aux`.
#[test]
fn a_part_that_a_transfer_brought_is_not_handed_over_as_the_own_bar() {
    let (gate, f1) = said(&[("aux", 20.0, Gives), ("main", 12.0, Nothing)]);
    let by = "the part that the transfer 'P0' gave to setup 'Ahead1' still stands in the same chuck";
    assert!(gate.len() == 1 && gate[0].contains(by), "{gate:?}");
    assert!(f1.as_ref().is_err_and(|e| e.contains(by)), "{f1:?}");
}
