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
//! camcraft_app::posting (the posted stock top), camcraft_app::stock_turn and
//! camcraft_app::cutting_turn (the size that turns), camcraft_app::operation::transfer (the chuck that
//! is full), camcraft_app::transfer_carry (the second hand-over, the gap at the blade).
//! Lane shape: all tests here run in seconds.

use camcraft_app::operation::HeightReference;
use camcraft_app::commands::SetSetupStockSource;
use camcraft_app::setup_stock::{self, StockSource};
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

/// Pre-read of 3db18db2: Sub has no stock of its own, and the piece has the 12 mm of the bar.
#[test]
fn the_swept_radius_and_the_working_diameter_of_stage_2_are_those_of_the_piece() {
    let (world, _h) = handed();
    let r = camcraft_app::stock_turn::turn_radius_for(&world, Some("Sub"), [0.0, 0.0]).expect("the radius of the piece");
    assert!((r - 6.0).abs() < 1e-3, "{r}");
    let d = camcraft_app::cutting_turn::working_diameter(&world, Some("Sub")).expect("the diameter of the piece");
    assert!((d - 12.0).abs() < 1e-3, "{d}");
}

/// The document after T1 and F1 with two more setups: Third on work spindle `aux` with a bar of
/// its own, and Back on the main spindle.
pub(super) fn four_setups(machine: &Machine) -> (World, History) {
    let (world, mut h) = carry_world(true, machine.clone());
    hand_over(&world, &mut h, transfer());
    face_in_sub(&world, &mut h).expect("F1 generates in Sub");
    for (name, spindle, offset) in [("Third", "aux", 2), ("Back", "main", 3)] {
        h.execute(&world, CreateSetup::new(&world, Some(name), None).expect("a setup"));
        h.execute(&world, SetSetupSpindle::new(&world, name, Some(spindle.into())).expect("its spindle"));
        h.execute(&world, SetSetupWorkOffset::new(&world, name, Some(offset)).expect("its work offset"));
    }
    h.execute(&world, ActivateSetup::new(&world, Some("Third")).expect("activate Third"));
    if setup_stock::effective(&world, "Third") != Some(StockSource::Own) {
        h.execute(&world, SetSetupStockSource::new(&world, "Third", StockSource::Own).expect("its own stock"));
    }
    let bar = camcraft_app::stock::StockShape::Cylinder { diameter: 12.0, height: 44.0 };
    let at = Location { pos: Point3::new(0.0, 0.0, -16.0), ..Location::default() };
    h.execute(&world, SetStock::new(&world, bar, at).expect("a bar in Third"));
    (world, h)
}

/// T2 in the active setup, with no cut of its own, that gives to `to`.
fn t2(world: &World, h: &mut History, to: &str) {
    let params = OpParams::Transfer(TransferOp { to_setup: to.to_owned(), part_off: None, ..transfer() });
    h.execute(world, CreateOperation::new(world, "T2", BLADE, SrcRef::Entity("part".into()), params).expect("the door lets T2 in"));
}

/// The problems of the program gate that name T2.
fn said_of_t2(world: &World, machine: &Machine) -> Vec<String> {
    let all = camcraft_app::machine::check_document(world, machine).expect("checks").problems;
    all.into_iter().filter(|p| p.starts_with("T2")).collect()
}

#[test]
fn a_transfer_back_to_the_chuck_that_holds_the_bar_is_refused_by_name() {
    let machine = worded_lathe_with(camcraft_post::machine::ZSense::Post);
    let (world, mut h) = four_setups(&machine);
    t2(&world, &mut h, "Back");
    h.execute(&world, GenerateOperation::new(&world, "T2").expect("T2 has no cut of its own"));
    let said = said_of_t2(&world, &machine);
    assert!(said.iter().any(|p| p.contains("work spindle 'main' still holds the bar that the transfer 'T1'")), "{said:?}");
    assert!(!said.iter().any(|p| p.contains("cannot hand that piece on")), "Third has its own bar: {said:?}");
}

/// The cure is one that the door allows: `unload` in T1 is refused while an operation follows it.
#[test]
fn a_second_part_for_a_full_chuck_is_refused_with_a_cure_that_works() {
    let machine = worded_lathe_with(camcraft_post::machine::ZSense::Post);
    let (world, _h) = four_setups(&machine);
    let params = OpParams::Transfer(TransferOp { to_setup: "Sub".to_owned(), part_off: None, ..transfer() });
    let said = camcraft_app::operation::transfer::problems(&world, "T2", Some("Back"), &params, Some(&machine));
    let full = said.iter().find(|p| p.contains("still holds the part that the transfer 'T1' gave it")).unwrap_or_else(|| panic!("{said:?}"));
    assert!(full.contains("delete or suppress one of the two transfers") && !full.contains("unload"), "{full}");
}

#[test]
fn a_piece_that_came_by_a_transfer_is_not_handed_on() {
    // T2 in a turned setup does not generate (the next test) and a stored path of it reads as
    // outdated, so the gate's own words are read from the check of the operation.
    let machine = worded_lathe_with(camcraft_post::machine::ZSense::Post);
    let (world, mut h) = four_setups(&machine);
    h.execute(&world, ActivateSetup::new(&world, Some("Sub")).expect("activate Sub"));
    t2(&world, &mut h, "Third");
    let op = model::operation_of(&world, &model::find_by_name(&world, "T2").expect("T2")).expect("its data");
    let said = camcraft_app::operation::transfer::problems(&world, "T2", op.setup.as_deref(), &op.params, Some(&machine));
    assert!(said.iter().any(|p| p.contains("setup 'Sub' works on what setup 'Main' leaves")), "{said:?}");
}

/// The straight way back, from the setup that took the piece itself, does not even generate.
#[test]
fn a_transfer_out_of_the_receiving_setup_is_refused_by_name() {
    let (world, mut h) = handed();
    face_in_sub(&world, &mut h).expect("F1 generates in Sub");
    let t2 = OpParams::Transfer(TransferOp { to_setup: "Main".to_owned(), part_off: None, ..transfer() });
    let said = match CreateOperation::new(&world, "T2", BLADE, SrcRef::Entity("part".into()), t2) {
        Err(e) => e.to_string(),
        Ok(make) => {
            h.execute(&world, make);
            GenerateOperation::new(&world, "T2").err().map(|e| e.to_string()).unwrap_or_default()
        }
    };
    assert!(said.contains("T2"), "refused by name: {said}");
}

/// T1 with a grip of `grip` in a chuck whose jaws are `jaws` high, or with no chuck bound to Sub.
fn with_grip(grip: f64, jaws: Option<f64>, unload: bool) -> (World, History) {
    let (world, mut h) = carry_world(false, sub_lathe());
    if let Some(jaws) = jaws {
        let Accessory::ThreeJawChuck(c) = sub_chuck() else { panic!("a three-jaw chuck") };
        let deep = Accessory::ThreeJawChuck(camcraft_app::accessory::JawChuck { jaw_height: jaws, ..c });
        let place = InsertAccessory::new(&world, &deep, Some("Sub"), AccessoryPlacement::At(Location::default())).expect("the chuck");
        h.execute(&world, place);
        h.execute(&world, ActivateSetup::new(&world, Some("Main")).expect("activate"));
        h.execute(&world, AlignPartToSetup::new(&world, "Sub", Some(flip_at(jaws - grip))).expect("turned over"));
    }
    hand_over(&world, &mut h, TransferOp { grip_length: grip, unload, ..transfer() });
    (world, h)
}

/// T1 with a grip of `grip` in a chuck whose jaws are 40 mm high, and F1 behind it.
fn gripped(grip: f64) -> String {
    refused(|| with_grip(grip, Some(40.0), false))
}

/// The same cut with no operation behind it: an unload, and a Sub with no work, `own` with its own
/// stock. With no chuck in Sub the seat check has nothing to judge, so the transfer says it itself.
#[test]
fn the_blade_beside_the_jaws_needs_no_later_operation_to_be_refused() {
    let between = "between the jaws of the receiving chuck and the blade";
    for (unload, own) in [(true, true), (true, false), (false, false)] {
        let deep = Some(40.0);
        let cases = [(38.0, deep, Some(between)), (37.5, deep, Some(between)), (37.0, Some(30.0), Some("is deeper than chuck")), (37.0, deep, None)];
        let no_chuck = [(38.0, None, Some(between)), (37.5, None, Some(between)), (37.0, None, None)];
        for (grip, jaws, says) in cases.into_iter().chain(no_chuck) {
            let (world, mut h) = with_grip(grip, jaws, unload);
            if own {
                h.execute(&world, SetSetupStockSource::new(&world, "Sub", StockSource::Own).expect("its own stock"));
            }
            let gate = camcraft_app::posting::verification_gate(&world);
            let of_t1 = |w: &str| gate.iter().any(|p| p.contains("T1") && p.contains(w));
            match says {
                Some(w) => assert!(of_t1(w), "{unload} {own} {grip} {jaws:?}: {gate:?}"),
                None => assert!(!of_t1(between) && !of_t1("is deeper than chuck"), "{unload} {own} {jaws:?}: {gate:?}"),
            }
        }
    }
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
