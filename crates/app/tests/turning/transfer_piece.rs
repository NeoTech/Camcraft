//! #7357 (pre-read of head 51afbc03): the stock of the second stage is the piece, not the bar,
//! for each reader; a chuck that is closed on something is not opened for a transfer; a piece is
//! handed over once; and the blade keeps a gap to the jaws.
//!
//! Expected values are those of `transfer_carry.rs`: the bar would be Sub z 10..54, the kept
//! piece is Sub z 10..48. A grip of 37.5 mm on the 38 mm piece leaves 0.5 mm to the blade, one of
//! 37 mm leaves 1 mm.
//!
//! Provenance: our own tests; the fixture is that of `transfer_carry.rs`.
//!
//! Gate map (#4599): covers camcraft_app::setup_stock (the carried box and shell),
//! camcraft_app::posting (the posted stock top), camcraft_app::operation::transfer (the chuck that
//! is full), camcraft_app::transfer_carry (the second hand-over, the gap at the blade).
//! Lane shape: all tests here run in seconds.

use camcraft_app::operation::HeightReference;
use camcraft_app::setup_stock;
use camcraft_post::post::cnc::Record;

use super::*;
use crate::turning_transfer_post::worded_lathe_with;

fn near(got: f64, want: f64) -> bool {
    (got - want).abs() < 1e-6
}

#[test]
fn the_heights_and_the_shell_of_stage_2_stand_on_the_piece_and_not_on_the_bar() {
    let (world, mut h) = handed();
    let b = setup_stock::effective_stock_aabb(&world, Some("Sub")).expect("the piece");
    assert!(near(b.min.z, END_B) && near(b.max.z, TOP_B), "z {}..{}", b.min.z, b.max.z);
    let shell = setup_stock::effective_stock_facets(&world, Some("Sub")).expect("its shell");
    let top = shell.iter().flat_map(|t| [t.a.z, t.b.z, t.c.z]).fold(f64::MIN, f64::max);
    assert!(near(top, TOP_B), "the shell ends at {top}");
    let of = |reference| Height::of(reference, 0.0).z_for(&world, Some("Sub"));
    assert!(near(of(HeightReference::TopOfStock).expect("top"), TOP_B));
    assert!(near(of(HeightReference::BottomOfStock).expect("bottom"), END_B));
    // The giving setup still stands on its bar.
    let main = setup_stock::effective_stock_aabb(&world, Some("Main")).expect("the bar");
    assert!(near(main.min.z, -16.0) && near(main.max.z, FAR_END));
    // A cut from the top of the stock starts at the parted face: its first pass is in the piece.
    h.execute(&world, ActivateSetup::new(&world, Some("Sub")).expect("activate Sub"));
    let OpParams::Facing { tolerance, clearance_z, bottom_z, stepdown, feed, plunge_feed, picks, .. } = facing() else { panic!("a Facing") };
    let top_z = Height::of(HeightReference::TopOfStock, 0.0);
    let face = OpParams::Facing { tolerance, clearance_z, top_z, bottom_z, stepdown, feed, plunge_feed, picks };
    h.execute(&world, CreateOperation::new(&world, "F1", INSERT, SrcRef::Entity("part".into()), face).expect("F1"));
    h.execute(&world, GenerateOperation::new(&world, "F1").expect("F1 generates"));
    let path = model::toolpath_of(&world, &model::find_by_name(&world, "F1").expect("F1")).expect("a path").path;
    let feeds = path.moves.iter().filter(|m| m.kind == camcraft_app::cl::MoveKind::Feed).map(|m| m.to.z);
    let first = feeds.fold(f64::MIN, f64::max);
    assert!(first < TOP_B + 2.0, "the highest feed end {first} is in the air where only the bar was");
}

#[test]
fn the_posted_stock_top_of_stage_2_is_that_of_the_piece() {
    let (world, mut h) = carry_world(true, worded_lathe_with(camcraft_post::machine::ZSense::Post));
    hand_over(&world, &mut h, transfer());
    face_in_sub(&world, &mut h).expect("F1 generates in Sub");
    let records = camcraft_app::posting::stream_records(&world).expect("the stream");
    let tops: Vec<String> = records
        .iter()
        .filter_map(|r| match r {
            Record::Param { name, value } if name == "StockZTop" => Some(format!("{value:?}")),
            _ => None,
        })
        .collect();
    assert_eq!(tops.len(), 2, "one for each section: {tops:?}");
    assert!(tops[0].contains("28") && tops[1].contains("48"), "{tops:?}");
}

/// The document after T1 with a third setup Back on work spindle `spindle`, that takes what Sub
/// leaves, and T2 in Sub that gives to it. The problems of the program gate that name T2.
fn passed_on(spindle: &str) -> Vec<String> {
    let machine = worded_lathe_with(camcraft_post::machine::ZSense::Post);
    let (world, mut h) = carry_world(true, machine.clone());
    hand_over(&world, &mut h, transfer());
    h.execute(&world, CreateSetup::new(&world, Some("Back"), None).expect("setup 3"));
    h.execute(&world, SetSetupSpindle::new(&world, "Back", Some(spindle.into())).expect("its spindle"));
    h.execute(&world, SetSetupWorkOffset::new(&world, "Back", Some(2)).expect("G56"));
    face_in_sub(&world, &mut h).expect("F1 generates in Sub");
    let t2 = OpParams::Transfer(TransferOp { to_setup: "Back".to_owned(), part_off: None, ..transfer() });
    let make = CreateOperation::new(&world, "T2", BLADE, SrcRef::Entity("part".into()), t2).expect("the door lets T2 in");
    h.execute(&world, make);
    h.execute(&world, GenerateOperation::new(&world, "T2").expect("T2 has no cut of its own"));
    let all = camcraft_app::machine::check_document(&world, &machine).expect("checks").problems;
    all.into_iter().filter(|p| p.starts_with("T2")).collect()
}

#[test]
fn a_transfer_back_to_the_chuck_that_holds_the_bar_is_refused_by_name() {
    let said = passed_on("main");
    assert!(said.iter().any(|p| p.contains("work spindle 'main' still holds the bar that the transfer 'T1'")), "{said:?}");
}

#[test]
fn a_piece_that_came_by_a_transfer_is_not_handed_on() {
    let said = passed_on("aux");
    assert!(said.iter().any(|p| p.contains("setup 'Sub' works on what setup 'Main' leaves")), "{said:?}");
    assert!(!said.iter().any(|p| p.contains("still holds")), "the third chuck is empty: {said:?}");
}

/// T1 with a grip of `grip` in a chuck whose jaws are 40 mm high, and F1 behind it.
fn gripped(grip: f64) -> String {
    refused(|| {
        let (world, mut h) = carry_world(false, sub_lathe());
        let Accessory::ThreeJawChuck(c) = sub_chuck() else { panic!("a three-jaw chuck") };
        let deep = Accessory::ThreeJawChuck(camcraft_app::accessory::JawChuck { jaw_height: 40.0, ..c });
        let place = InsertAccessory::new(&world, &deep, Some("Sub"), AccessoryPlacement::At(Location::default())).expect("the chuck");
        h.execute(&world, place);
        h.execute(&world, ActivateSetup::new(&world, Some("Main")).expect("activate"));
        h.execute(&world, AlignPartToSetup::new(&world, "Sub", Some(flip_at(40.0 - grip))).expect("turned over"));
        hand_over(&world, &mut h, TransferOp { grip_length: grip, ..transfer() });
        (world, h)
    })
}

#[test]
fn a_blade_that_would_cut_beside_the_jaws_is_refused_by_name() {
    for grip in [38.0, 37.5] {
        let said = gripped(grip);
        assert!(said.contains("T1") && said.contains("between the jaws of the receiving chuck and the blade"), "{grip}: {said}");
    }
    // One millimetre is enough: the gap no longer stops it.
    let said = gripped(37.0);
    assert!(!said.contains("between the jaws"), "{said}");
}
