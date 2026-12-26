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
//! Gate map (#4599): covers camcraft_app::transfer_carry (behind).
//! Lane shape: all tests here run in seconds.

use camcraft_app::commands::{SetSetupStockSource, operation::ReorderSetup};
use camcraft_app::setup_stock::{self, StockSource};
use camcraft_app::stock::StockShape;

use super::*;

const STILL: &str = "still stands in the same chuck";

/// What a setup ahead of Main does.
#[derive(Clone, Copy, PartialEq)]
enum Does {
    Nothing,
    PartsOff,
    /// Hands its whole part to the setup behind it.
    Gives,
}
use Does::{Gives, Nothing, PartsOff};

/// The setups `ahead` of Main and Sub (work spindle, diameter of its own bar, work). Then T1 in
/// Main, and F1 in Sub: what the program gate says of T1, and F1's refusal.
fn said(ahead: &[(&str, f64, Does)]) -> (Vec<String>, Result<(), String>) {
    let (world, mut h) = carry_world(true, sub_lathe());
    let name = |i: usize| format!("Ahead{i}");
    for (i, (spindle, diameter, _)) in ahead.iter().enumerate() {
        let s = name(i);
        h.execute(&world, CreateSetup::new(&world, Some(&s), None).expect("a setup"));
        h.execute(&world, SetSetupSpindle::new(&world, &s, Some((*spindle).into())).expect("its spindle"));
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
    h.execute(&world, ActivateSetup::new(&world, Some("Main")).expect("activate Main"));
    assert_eq!(setup_stock::effective(&world, "Main"), Some(StockSource::Own), "Main keeps its own bar");
    hand_over(&world, &mut h, transfer());
    let all = camcraft_app::machine::check_document(&world, &sub_lathe()).expect("checks").problems;
    (all.into_iter().filter(|p| p.starts_with("T1") && p.contains(STILL)).collect(), face_in_sub(&world, &mut h))
}

/// T1 and F1 are refused, and the text names Main and the first setup.
fn refused_for_the_first(ahead: &[(&str, f64, Does)]) {
    let (gate, f1) = said(ahead);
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

/// The control: the same bar with no cut in it, and a cut in the chuck of another spindle.
#[test]
fn an_idle_setup_or_another_spindle_before_it_does_not_hold_the_transfer() {
    for ahead in [("main", 12.0, Nothing), ("aux", 12.0, PartsOff)] {
        let (gate, f1) = said(&[ahead]);
        assert!(gate.is_empty() && f1.is_ok(), "{}: {gate:?} {f1:?}", ahead.0);
    }
}

/// The control: the chuck of Main gave its whole part away, so the bar of Main is a new one.
#[test]
fn a_chuck_that_gave_its_whole_part_away_takes_a_new_bar() {
    let (gate, f1) = said(&[("main", 20.0, Gives), ("sub", 12.0, Nothing)]);
    assert!(gate.is_empty() && !f1.as_ref().is_err_and(|e| e.contains(STILL)), "{gate:?} {f1:?}");
}
