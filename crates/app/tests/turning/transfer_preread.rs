//! #7357: the hand-over cases that a second reader named, where a chuck closes on nothing, or
//! where a spindle works with no part or with two. Each one is refused by name, at the door, in
//! the program gate or at the post, or the seat check holds the post.
//!
//! Expected values come from the documents of `turning_transfer` (setup Main, then setup Sub) and
//! of `turning_transfer_carry` (the 12 mm bar, a grip of 20 mm, the travel 0..600 of the
//! sub-spindle), and from the 1500 rpm that one machine states here.
//!
//! Gate map (#4599): covers camcraft_app::operation::transfer (the order of hand-overs),
//! camcraft_app::transfer_carry (a stage 2 that takes no piece over), camcraft_app::seat_check
//! (the pick-off), camcraft_app::posting (the spindle's own ceiling in the posted stream).
//! Lane shape: all tests here run in seconds.

use flecs_ecs::prelude::World;

use camcraft_app::commands::{
    ActivateSetup, CreateOperation, CreateSetup, GenerateOperation, History, LoadMachine, SetSetupSpindle, SetSetupStockSource,
    SetSetupWorkOffset, SetStock, operation::ReorderSetup,
};
use camcraft_app::operation::{OpParams, SrcRef, TransferOp};
use camcraft_app::geometry::Point3;
use camcraft_app::machine::Machine;
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::seat_check::{self, Level};
use camcraft_app::setup_stock::StockSource;

use crate::turning_transfer::{part_params, transfer, two_stage_world};
use crate::turning_transfer_carry::{carry_world, face_in_sub, hand_over, transfer as with_cut};
use crate::turning_transfer_post::worded_lathe_with;

/// Makes and generates the operation; the refusal of either step.
fn try_op(world: &World, h: &mut History, name: &str, params: OpParams) -> Result<(), String> {
    let make = CreateOperation::new(world, name, "GT-0300", SrcRef::Entity("bar".into()), params).map_err(|e| e.to_string())?;
    h.execute(world, make);
    let run = GenerateOperation::new(world, name).map_err(|e| e.to_string())?;
    h.execute(world, run);
    Ok(())
}

/// All that stops the program of `world`: the gate's problems, the seat check's holds, and the
/// refusal of the post. Empty when the program posts.
fn stops(world: &World, machine: &Machine, tag: &str) -> Vec<String> {
    let mut out = match camcraft_app::machine::check_document(world, machine) {
        Ok(c) => c.problems,
        Err(e) => vec![e.to_string()],
    };
    out.extend(seat_check::findings(world).into_iter().filter(|f| f.level == Level::Hold).map(|f| format!("{f:?}")));
    let path = std::env::temp_dir().join(format!("camcraft-7357-{tag}-{}.nc", std::process::id()));
    out.extend(camcraft_app::posting::post_setup(world, &path).err().map(|e| e.to_string()));
    let _ = std::fs::remove_file(&path);
    out
}

/// The lathe that states every word of the hand-over, so that only the case itself can stop a
/// program.
fn lathe() -> Machine {
    worded_lathe_with(camcraft_post::machine::ZSense::Post)
}

/// The document of `two_stage_world` on [`lathe`].
fn two_stages() -> (World, History) {
    let (world, mut h) = two_stage_world();
    h.execute(&world, LoadMachine::new(&world, "words.mch".into(), Some(lathe())).expect("machine"));
    (world, h)
}

/// A bar of the setup `name`'s own, from z `low`, 50 mm long.
fn own_bar(world: &World, h: &mut History, name: &str, low: f64) {
    h.execute(world, ActivateSetup::new(world, Some(name)).expect("activate"));
    if camcraft_app::setup_stock::effective(world, name) != Some(StockSource::Own) {
        h.execute(world, SetSetupStockSource::new(world, name, StockSource::Own).expect("its own stock"));
    }
    let at = Location { pos: Point3::new(0.0, 0.0, low), ..Location::default() };
    h.execute(world, SetStock::new(world, StockShape::Cylinder { diameter: 12.0, height: 50.0 }, at).expect("a bar"));
}

fn keep() -> TransferOp {
    TransferOp { unload: false, ..transfer() }
}

#[test]
fn a_pickoff_that_the_withdraw_does_not_leave_is_refused_by_name() {
    // Pick-off and withdraw both at 0, the values of a transfer that nobody filled in.
    let (world, mut h) = carry_world(true, lathe());
    let zero = TransferOp { pickoff_z: 0.0, withdraw_z: 0.0, ..with_cut() };
    let said = match CreateOperation::new(&world, "T1", "GT-0300", SrcRef::Entity("part".into()), OpParams::Transfer(zero.clone())) {
        Err(e) => vec![e.to_string()],
        Ok(_) => {
            hand_over(&world, &mut h, zero);
            stops(&world, &lathe(), "zero")
        }
    };
    assert!(said.iter().any(|w| w.contains("T1") && w.contains("pick-off")), "{said:?}");
}

#[test]
fn a_stage_2_on_its_own_stock_behind_a_transfer_is_refused_by_name() {
    let (world, mut h) = carry_world(true, lathe());
    hand_over(&world, &mut h, with_cut());
    own_bar(&world, &mut h, "Sub", 0.0);
    let said = match face_in_sub(&world, &mut h) {
        Err(e) => vec![e],
        Ok(()) => stops(&world, &lathe(), "own"),
    };
    assert!(said.iter().any(|w| w.contains("T1") && w.contains("'Sub'") && w.contains("stock")), "{said:?}");
}

#[test]
fn a_stage_2_that_does_not_follow_stage_1_is_refused_by_name() {
    // A third setup, on the main spindle, between the hand-over and stage 2.
    let (world, mut h) = carry_world(true, lathe());
    hand_over(&world, &mut h, with_cut());
    h.execute(&world, CreateSetup::new(&world, Some("Mid"), None).expect("setup 3"));
    h.execute(&world, SetSetupSpindle::new(&world, "Mid", Some("main".into())).expect("main spindle"));
    h.execute(&world, SetSetupWorkOffset::new(&world, "Mid", Some(2)).expect("G56"));
    own_bar(&world, &mut h, "Mid", -16.0);
    // A setup that carries the piece cannot be moved away from the one ahead: the command
    // refuses it. On its own stock it can.
    own_bar(&world, &mut h, "Sub", 0.0);
    h.execute(&world, ReorderSetup::new(&world, "Mid", 1).expect("Mid ahead of Sub"));
    let said = match face_in_sub(&world, &mut h) {
        Err(e) => vec![e],
        Ok(()) => stops(&world, &lathe(), "mid"),
    };
    assert!(said.iter().any(|w| w.contains("T1") && w.contains("'Sub'")), "{said:?}");
}

#[test]
fn a_transfer_to_a_setup_ahead_of_its_own_is_refused_by_name() {
    let (world, mut h) = two_stages();
    own_bar(&world, &mut h, "Sub", -16.0);
    let back = TransferOp { to_setup: "Main".to_owned(), ..keep() };
    let said = match try_op(&world, &mut h, "T1", OpParams::Transfer(back)) {
        Err(e) => vec![e],
        Ok(()) => stops(&world, &lathe(), "back"),
    };
    assert!(said.iter().any(|w| w.contains("T1") && w.contains("'Main'") && w.contains("ahead")), "{said:?}");
}

#[test]
fn an_operation_on_the_giving_spindle_after_it_gave_the_part_is_refused_by_name() {
    // The transfer has no cut: the giving chuck opened, and the part is gone.
    let (world, mut h) = two_stages();
    try_op(&world, &mut h, "T1", OpParams::Transfer(keep())).expect("T1");
    let said = match try_op(&world, &mut h, "P1", part_params()) {
        Err(e) => vec![e],
        Ok(()) => stops(&world, &lathe(), "empty"),
    };
    assert!(said.iter().any(|w| w.contains("T1") && w.contains("'P1'")), "{said:?}");
}

#[test]
fn a_second_transfer_to_a_spindle_that_holds_a_part_is_refused_by_name() {
    let (world, mut h) = two_stages();
    try_op(&world, &mut h, "T1", OpParams::Transfer(keep())).expect("T1");
    let said = match try_op(&world, &mut h, "T2", OpParams::Transfer(keep())) {
        Err(e) => vec![e],
        Ok(()) => stops(&world, &lathe(), "full"),
    };
    assert!(said.iter().any(|w| w.contains("T2") && w.contains("'T1'")), "{said:?}");
}

#[test]
fn a_posted_speed_over_the_sub_spindles_own_maximum_is_refused_by_name() {
    // The stage-2 facing turns at its tool's 2500 rpm; this sub-spindle states 1500.
    let mut slow = lathe();
    for w in slow.work_spindles.iter_mut().filter(|w| w.id == "sub") {
        w.max_speed = Some(1500.0);
    }
    let (world, mut h) = carry_world(true, slow.clone());
    hand_over(&world, &mut h, with_cut());
    face_in_sub(&world, &mut h).expect("F1 generates in Sub");
    let said = stops(&world, &slow, "speed");
    assert!(said.iter().any(|w| w.contains("'sub'") && w.contains("maximum")), "{said:?}");
}
