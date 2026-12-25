//! #4599 part c: each reader of the way of the stock says no by name where a
//! transfer hands over the piece. The column walk cannot give that piece, and
//! the bar that it was cut off is longer: here the bar ends at Sub z 54 and the
//! kept piece at z 48.
//! Provenance: our own tests; the fixture is that of `transfer_carry.rs`.
//!
//! Gate map (#4599): covers camcraft_app::rest (standing), camcraft_app::setup_sheet
//! (taken), camcraft_app::operation (setup_probe_aim), camcraft_app::stock_sim (the carry refusal).

use camcraft_app::commands::SetSetupProbeWorkOffset;
use camcraft_app::setup_stock::StockSource;
use camcraft_app::stock_sim::carry::TRANSFER_WALK_REFUSAL;

use super::*;

const PROBE: &str = "PROBE-6";

#[test]
fn the_setup_probe_after_a_transfer_is_refused_and_never_aims_at_the_bar() {
    // A probe is milling work, so the machine is a mill-turn.
    let (world, mut h) = carry_world(true, Machine { kind: Some("mill-turn".to_owned()), ..sub_lathe() });
    hand_over(&world, &mut h, transfer());
    let probe = camcraft_app::tools::catalog().into_iter().find(|(_, t)| t.kind == camcraft_app::tools::ToolKind::Probe);
    h.execute(&world, camcraft_app::commands::AddTool::new(&world, PROBE, probe.expect("a catalog probe").1).expect("probe"));
    h.execute(&world, ActivateSetup::new(&world, Some("Sub")).expect("activate Sub"));
    let said = match SetSetupProbeWorkOffset::new(&world, Some("Sub"), true) {
        Err(e) => e.to_string(),
        Ok(on) => {
            h.execute(&world, on);
            GenerateOperation::new(&world, "ProbeWCS1").err().map(|e| e.to_string()).unwrap_or_default()
        }
    };
    assert!(said.contains(TRANSFER_WALK_REFUSAL), "{said}");
}

#[test]
fn a_clip_after_a_transfer_does_not_read_the_bar_as_the_piece() {
    let (world, mut h) = handed();
    face_in_sub(&world, &mut h).expect("F1 generates in Sub");
    // A third setup in the same hold as Sub, with its own stock.
    h.execute(&world, CreateSetup::new(&world, Some("Sub2"), None).expect("setup 3"));
    h.execute(&world, SetSetupSpindle::new(&world, "Sub2", Some("sub".into())).expect("sub spindle"));
    h.execute(&world, AlignPartToSetup::new(&world, "Sub2", Some(flip_at(END_B))).expect("as Sub"));
    assert_eq!(camcraft_app::setup_stock::effective(&world, "Sub2"), Some(StockSource::Own));
    h.execute(&world, ActivateSetup::new(&world, Some("Sub2")).expect("activate Sub2"));
    h.execute(&world, CreateOperation::new(&world, "F2", INSERT, SrcRef::Entity("part".into()), facing()).expect("F2"));
    assert!(camcraft_app::setup_stock::same_hold(&world, "Sub", "Sub2"));
    let said = camcraft_app::rest::standing_stock(&world, "F2", Some("Sub2")).err().unwrap_or_default();
    assert!(said.contains(TRANSFER_WALK_REFUSAL), "{said}");
}

#[test]
fn the_setup_sheet_does_not_state_the_bar_as_the_stock_that_comes_in() {
    let (world, mut h) = handed();
    face_in_sub(&world, &mut h).expect("F1 generates in Sub");
    let sheet = camcraft_app::setup_sheet::render(&world, Some("Sub")).expect("the sheet of Sub");
    assert!(sheet.contains(&format!("incoming not known: carrying the machined stock from setup 'Main' into setup 'Sub': {TRANSFER_WALK_REFUSAL}")), "{sheet}");
}
