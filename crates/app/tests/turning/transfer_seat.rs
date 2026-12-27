//! #4599 with #8305: the workholding check of a setup that a Transfer hands the part to. The
//! transfer states how deep the chuck grips, so the piece stands off the chuck's face and that
//! gap is not a fault. The grip diameter is still judged.
//!
//! Expected values come from the inputs of `transfer_carry`: a 12 mm bar, a 20 mm grip in 30 mm
//! jaws (so a gap of 10 mm). A chuck set to 14 mm is 2 mm too wide, 1 mm on each side, which is
//! more than the 0.5 mm grid cell.
//!
//! Gate map (#4599): covers camcraft_app::seat_check (transfer), camcraft_app::transfer_carry
//! (the grab's chuck).
//! Lane shape: all tests here run in seconds.

use flecs_ecs::prelude::World;

use camcraft_app::accessory::{Accessory, JawChuck};
use camcraft_app::commands::{AccessoryPlacement, ConfirmHang, CreateOperation, GenerateOperation, History, InsertAccessory, SetAccessory, SetSetupStockSource, SetStock};
use camcraft_app::drilling::{CycleChoice, Hole};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::Point3;
use camcraft_app::operation::{Height, OpParams, SrcRef, TransferOp};
use camcraft_app::schema::Location;
use camcraft_app::seat_check::{self, Finding, Level};
use camcraft_app::setup_stock::StockSource;
use camcraft_app::stock::StockShape;

use super::turning_transfer::{add_tool, sub_lathe};
use super::turning_transfer_carry::{carry_world, face_in_sub, hand_over, sub_chuck, transfer};

const CHUCK: &str = "3-jaw chuck";

/// The two-stage document, with or without a stage-1 operation ahead of the transfer.
fn two_stage(cut_ahead: bool) -> (World, History) {
    let (world, mut h) = carry_world(true, sub_lathe());
    if cut_ahead {
        // A centre drill from the bar's end at z 28 down to z 18. It leaves the outside as it is,
        // but the program has an operation ahead: the piece is read from its field.
        add_tool(&world, &mut h, "DR-0400");
        let hole = Hole { xy: Point2::new(0.0, 0.0), radius: 2.0, entry_z: 28.0, floor_z: 18.0, through: false, stepped: false };
        let drill = OpParams::Drill {
            break_through: None,
            break_through_from: Default::default(),
            clearance_z: Height::fixed(40.0),
            retract_z: None,
            top_z: Height::fixed(28.0),
            bottom_z: None,
            cycle: CycleChoice::Auto,
            peck: 0.0,
            dwell: 0.0,
            feed: 120.0,
            plunge_feed: 80.0,
            holes: vec![hole],
            cross: vec![],
            picks: Default::default(),
            deep_peck: None,
        };
        h.execute(&world, CreateOperation::new(&world, "D0", "DR-0400", SrcRef::Entity("part".into()), drill).expect("D0"));
        h.execute(&world, GenerateOperation::new(&world, "D0").expect("D0 generates"));
    }
    hand_over(&world, &mut h, transfer());
    face_in_sub(&world, &mut h).expect("F1 generates in Sub");
    (world, h)
}

fn grip(world: &World, h: &mut History, d: f64) {
    let Accessory::ThreeJawChuck(c) = sub_chuck() else { panic!("a three-jaw chuck") };
    let next = Accessory::ThreeJawChuck(JawChuck { grip_diameter: d, ..c });
    h.execute(world, SetAccessory::new(world, CHUCK, next).expect("the grip"));
}

fn holds(world: &World) -> Vec<Finding> {
    seat_check::findings(world).into_iter().filter(|f| f.level == Level::Hold).collect()
}

#[test]
fn a_chuck_closed_on_the_uncut_bar_needs_no_word_for_the_gap_that_the_transfer_states() {
    let (world, _h) = two_stage(false);
    assert_eq!(seat_check::findings(&world), Vec::new());
}

#[test]
fn a_chuck_that_does_not_close_on_the_uncut_bar_holds_the_post() {
    let (world, mut h) = two_stage(false);
    grip(&world, &mut h, 14.0);
    let holds = holds(&world);
    assert_eq!(holds.len(), 1, "{holds:?}");
    let text = holds[0].text();
    assert!(text.contains(CHUCK) && text.contains("14.000") && text.contains("12.000") && text.contains("'T1'"), "{text}");
    assert!(holds[0].hang.is_none(), "no word covers jaws that do not touch");
    let gate = camcraft_app::posting::verification_gate(&world);
    assert!(gate.iter().any(|p| p.contains("14.000") && p.contains("12.000")), "{gate:?}");
}

#[test]
fn a_piece_that_stage_1_worked_waits_for_the_users_look_at_the_machine() {
    let (world, mut h) = two_stage(true);
    let before = holds(&world);
    assert_eq!(before.len(), 1, "{before:?}");
    assert!(before[0].by_eye() && before[0].text().contains("one grid cell"), "{}", before[0].text());
    h.execute(&world, ConfirmHang::new(&world, CHUCK).expect("the word"));
    assert_eq!(holds(&world), Vec::new());
    // The word is for these numbers: another grip asks again, and this one does not fit at all.
    grip(&world, &mut h, 14.0);
    let after = holds(&world);
    assert_eq!(after.len(), 1, "{after:?}");
    assert!(after[0].hang.is_none() && after[0].text().contains("inside that"), "{}", after[0].text());
}

/// A 16 mm bar that stage 1 turns to 12 mm where the chuck grips (Sub z 10 to 30 is Main z 28
/// down to 8). A chuck that is still set to the bar does not touch the piece: 2 mm on each side.
#[test]
fn a_bar_turned_smaller_ahead_of_the_transfer_is_held_at_the_diameter_of_the_bar() {
    let (world, mut h) = turned_bar();
    hand_over(&world, &mut h, transfer());
    face_in_sub(&world, &mut h).expect("F1 generates in Sub");
    // Closed on the turned 12 mm: the piece is known to a cell only, so the user looks.
    let turned = holds(&world);
    assert_eq!(turned.len(), 1, "{turned:?}");
    assert!(turned[0].by_eye() && turned[0].text().contains("one grid cell"), "{}", turned[0].text());
    // Closed on the bar as it came: the post is held and no word of the user lifts it.
    grip(&world, &mut h, 16.0);
    let bar = holds(&world);
    assert_eq!(bar.len(), 1, "{bar:?}");
    assert!(bar[0].hang.is_none() && bar[0].text().contains("inside that"), "{}", bar[0].text());
    let gate = camcraft_app::posting::verification_gate(&world);
    assert!(gate.iter().any(|p| p.contains("16.000") && p.contains("inside that")), "{gate:?}");
}

#[test]
fn other_steel_in_the_receiving_setup_is_never_passed_over() {
    let (world, mut h) = two_stage(false);
    let second = InsertAccessory::new(&world, &sub_chuck(), Some("Sub"), AccessoryPlacement::At(Location::default()));
    h.execute(&world, second.expect("a second chuck"));
    let holds = holds(&world);
    assert_eq!(holds.len(), 1, "{holds:?}");
    assert!(holds[0].fixture != CHUCK && holds[0].text().contains("cannot be judged"), "{}", holds[0].text());
}

/// Nothing works in Sub: T1 unloads the piece there, or Sub is idle, `own` with its own stock. The
/// chuck of Sub is all that holds the piece when T1 has cut it off.
#[test]
fn the_grip_on_a_piece_that_no_later_operation_works_on_is_judged() {
    for (unload, own) in [(true, false), (true, true), (false, false), (false, true)] {
        let (world, mut h) = carry_world(true, sub_lathe());
        hand_over(&world, &mut h, TransferOp { unload, ..transfer() });
        if own {
            h.execute(&world, SetSetupStockSource::new(&world, "Sub", StockSource::Own).expect("its own stock"));
        }
        assert_eq!(holds(&world), Vec::new(), "{unload} {own}: the chuck closes on the bar");
        grip(&world, &mut h, 20.0);
        let gate = camcraft_app::posting::verification_gate(&world);
        let said = gate.iter().any(|p| p.contains(CHUCK) && p.contains("20.000") && p.contains("12.000") && p.contains("'T1'"));
        assert!(said, "{unload} {own}: {gate:?}");
    }
}

/// The 16 mm bar is turned to 12 mm where the chuck grips, and T1 unloads the piece.
#[test]
fn the_grip_on_a_worked_piece_that_is_unloaded_is_judged() {
    for (d, own, says) in [(16.0, false, "inside that"), (12.0, false, "one grid cell"), (12.0, true, "set the stock of 'Sub'")] {
        let (world, mut h) = turned_bar();
        hand_over(&world, &mut h, TransferOp { unload: true, ..transfer() });
        if own {
            h.execute(&world, SetSetupStockSource::new(&world, "Sub", StockSource::Own).expect("its own stock"));
        }
        if d > 12.0 {
            grip(&world, &mut h, d);
        }
        let gate = camcraft_app::posting::verification_gate(&world);
        assert!(gate.iter().any(|p| p.contains(CHUCK) && p.contains(says)), "{d} {own}: {gate:?}");
    }
}

/// The document with a 16 mm bar that R0 turns to 12 mm where the chuck of Sub grips.
fn turned_bar() -> (World, History) {
    let (world, mut h) = carry_world(true, sub_lathe());
    let bar = StockShape::Cylinder { diameter: 16.0, height: 44.0 };
    let at = Location { pos: Point3::new(0.0, 0.0, -16.0), ..Location::default() };
    h.execute(&world, SetStock::new(&world, bar, at).expect("the 16 mm bar"));
    let rough = OpParams::ProfileRough {
        tolerance: 0.05,
        clearance_z: Height::fixed(40.0),
        top_z: Height::fixed(28.0),
        bottom_z: Height::fixed(4.0),
        stepdown: 0.8,
        stock_to_leave: 0.0,
        feed: 150.0,
        plunge_feed: 80.0,
        picks: Default::default(),
    };
    h.execute(&world, CreateOperation::new(&world, "R0", "TN-1600-0R8", SrcRef::Entity("part".into()), rough).expect("R0"));
    h.execute(&world, GenerateOperation::new(&world, "R0").expect("R0 generates"));
    (world, h)
}
