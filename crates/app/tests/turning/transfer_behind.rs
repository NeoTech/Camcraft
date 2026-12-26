//! #7357 (pre-read of head caba8890): a transfer reads the block and the operations of the giving
//! setup only. First stands ahead of Main in the same chuck, and Main, with a block of its own,
//! gives the part to Sub. What First left in the chuck is not in the hand-over: refused by name.
//!
//! Expected values come from the inputs: Main has a bar of 12 mm. First has that bar, or one of
//! 20 mm in the same place.
//!
//! Provenance: our own tests; the fixture is that of `transfer_carry.rs`.
//!
//! Gate map (#4599): covers camcraft_app::transfer_carry (behind).
//! Lane shape: all tests here run in seconds.

use camcraft_app::commands::{SetSetupStockSource, operation::ReorderSetup};
use camcraft_app::setup_stock::{self, StockSource};
use camcraft_app::stock::StockShape;

use super::*;

const STILL: &str = "still stands in the same chuck";

/// First ahead of Main and Sub, on `spindle` with its own bar of `diameter`, and with a part-off
/// when `cut`. Then T1 in Main, and F1 in Sub: what the program gate says of T1, and F1's refusal.
fn said(spindle: &str, diameter: f64, cut: bool) -> (Vec<String>, Result<(), String>) {
    let (world, mut h) = carry_world(true, sub_lathe());
    h.execute(&world, CreateSetup::new(&world, Some("First"), None).expect("a setup"));
    h.execute(&world, SetSetupSpindle::new(&world, "First", Some(spindle.into())).expect("its spindle"));
    h.execute(&world, SetSetupStockSource::new(&world, "First", StockSource::Own).expect("its own stock"));
    h.execute(&world, ReorderSetup::new(&world, "First", 0).expect("First ahead of Main"));
    h.execute(&world, ActivateSetup::new(&world, Some("First")).expect("activate First"));
    let at = Location { pos: Point3::new(0.0, 0.0, -16.0), ..Location::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Cylinder { diameter, height: 44.0 }, at).expect("a bar in First"));
    if cut {
        h.execute(&world, CreateOperation::new(&world, "P0", BLADE, SrcRef::Entity("part".into()), parting()).expect("P0"));
        h.execute(&world, GenerateOperation::new(&world, "P0").expect("P0 generates"));
    }
    h.execute(&world, ActivateSetup::new(&world, Some("Main")).expect("activate Main"));
    assert_eq!(setup_stock::effective(&world, "Main"), Some(StockSource::Own), "Main keeps its own bar");
    hand_over(&world, &mut h, transfer());
    let all = camcraft_app::machine::check_document(&world, &sub_lathe()).expect("checks").problems;
    (all.into_iter().filter(|p| p.starts_with("T1") && p.contains(STILL)).collect(), face_in_sub(&world, &mut h))
}

#[test]
fn a_smaller_block_in_the_chuck_of_a_bar_is_not_handed_over() {
    let (gate, f1) = said("main", 20.0, false);
    assert!(gate.len() == 1 && gate[0].contains("setup 'Main'") && gate[0].contains("setup 'First'"), "{gate:?}");
    assert!(f1.as_ref().is_err_and(|e| e.contains(STILL)), "{f1:?}");
}

#[test]
fn a_cut_of_the_setup_before_in_the_same_chuck_is_not_left_out() {
    let (gate, f1) = said("main", 12.0, true);
    assert_eq!(gate.len(), 1, "{gate:?}");
    assert!(f1.as_ref().is_err_and(|e| e.contains(STILL)), "{f1:?}");
}

/// The control: the same bar with no cut in it, and a cut in the chuck of another spindle.
#[test]
fn an_idle_setup_or_another_spindle_before_it_does_not_hold_the_transfer() {
    for (spindle, cut) in [("main", false), ("aux", true)] {
        let (gate, f1) = said(spindle, 12.0, cut);
        assert!(gate.is_empty() && f1.is_ok(), "{spindle}: {gate:?} {f1:?}");
    }
}
