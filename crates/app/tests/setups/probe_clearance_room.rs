//! #8908: the room that the setup probe has over the stock beside its block. A
//! clearance that the law of the first rapid does not hold stays, also at the
//! first generation, when the operations after the probe have no path yet.
//! The room is counted as the program states Z: with the zero of the work offset,
//! with the search under the touch, and with the paths of this setup only.
//! Gate map: covers app::commands::setup_probe and app::machine.
//! Provenance: our own blocks, our own numbers; the first document is the one of
//! our pre-review of the fourth version.

use super::*;
use camcraft_app::commands::{AddTool, SetWcsFlip, SetWcsOrigin};

/// Setup1 is a block of 80 x 80 x 311.5 with a Face to 311 on the machine whose Z
/// slide is 336.55 long. Setup2 in the same hold has a block of 60 x 90 x 15, the
/// probe, and after it a drill of 57 that goes down to Z3 inside that block. Only the probe is
/// generated here.
fn a_deep_drill_after_the_probe() -> (World, History) {
    let (world, mut h) = same_hold([80.0, 80.0, 311.5], Some(311.0), [60.0, 90.0, 15.0]);
    low_ceiling(&world, &mut h);
    let mut short = catalog_tool("DR-0400");
    short.holder_len = 5.0;
    h.execute(&world, AddTool::new(&world, "DR-SHORT", short).expect("a short drill"));
    let mut hole = one_hole();
    if let OpParams::Drill { holes, clearance_z, .. } = &mut hole {
        (holes[0].xy, holes[0].entry_z, holes[0].floor_z) = (Point2::new(0.0, 0.0), 15.0, 3.0);
        *clearance_z = Height::fixed(312.0);
    }
    h.execute(&world, ActivateSetup::new(&world, Some("Setup2")).expect("activate"));
    h.execute(&world, CreateOperation::new(&world, "Drill2", "DR-SHORT", SrcRef::Stock, hole).expect("drill"));
    (world, h)
}

/// The probe is first in its setup, so at the first "generate all" the drill after
/// it has no path, and the room for a raise is not proved. A clearance that the law
/// of the first rapid does not hold is not raised: the path and the program are
/// the ones of before, and the program posts.
#[test]
fn a_clearance_that_the_law_does_not_hold_stays_at_the_first_generation_and_the_program_posts() {
    for (z, down) in [(311.0021, "G00 G43 H01 Z311.002"), (311.01, "G00 G43 H01 Z311.01"), (320.0, "G00 G43 H01 Z320.")] {
        let (world, mut h) = a_deep_drill_after_the_probe();
        clearance(&world, &mut h, z);
        assert_eq!(path_of(&world, &mut h), Ok((15.0, z)), "the probe, generated before the drill");
        h.execute(&world, GenerateOperation::new(&world, "Drill2").expect("generates"));
        let way = post_of(&world).map(|_| posted_way(&world)[1].clone());
        assert_eq!(way, Ok(down.to_owned()), "clearance {z}");
    }
}

/// A clearance on the stock of 311 is one that the law holds (#9272), so the post
/// refuses it with no raise. At the first generation it goes to 336. With the drill
/// the slide is too short, and the refusal names the probe. Generated again, the
/// clearance is the one of the user, and the refusal is the one of the law.
#[test]
fn a_clearance_that_the_law_holds_on_the_stock_is_refused_with_and_without_the_raise() {
    for z in [311.0, 311.0015] {
        let (world, mut h) = a_deep_drill_after_the_probe();
        clearance(&world, &mut h, z);
        assert_eq!(path_of(&world, &mut h), Ok((15.0, 336.0)), "clearance {z}, generated before the drill");
        h.execute(&world, GenerateOperation::new(&world, "Drill2").expect("generates"));
        let why = post_of(&world).expect_err("the span is 346 of 336.55");
        assert!(why.contains("the program spans 346.000 mm in Z") && why.contains("ProbeWCS1: its clearance went 25 over the stock beside its block, which stands to Z311.000"), "clearance {z}: {why}");
        assert_eq!(path_of(&world, &mut h), Ok((15.0, z)), "clearance {z}, generated again: no room with the drill");
        let why = post_of(&world).expect_err("the law holds a start on the stock");
        assert!(why.contains("ProbeWCS1: the first rapid") && why.contains("on the stock top at Z311.000") && !why.contains("the program spans"), "clearance {z}: {why}");
    }
}

/// A clearance under the stock is raised at the first generation, when no path
/// says how low the drill goes. With the drill the Z slide is too short. The
/// refusal names the probe and the stock, and a new path of the probe keeps the
/// clearance of the user, because the room is known now.
#[test]
fn a_refusal_of_the_slide_names_the_probe_that_the_stock_raised() {
    let (world, mut h) = a_deep_drill_after_the_probe();
    clearance(&world, &mut h, 100.0);
    assert_eq!(path_of(&world, &mut h), Ok((15.0, 336.0)), "no path of the drill yet: the room is the one of the probe");
    h.execute(&world, GenerateOperation::new(&world, "Drill2").expect("generates"));
    let why = post_of(&world).expect_err("the span is 346 of 336.55");
    let (slide, reason) = (
        why.find("setup Setup2: the program spans 346.000 mm in Z (tip plus tool length), the slide is 336.550 mm long"),
        why.find("ProbeWCS1: its clearance went 25 over the stock beside its block, which stands to Z311.000: to Z336.000, which is part of the Z span of its setup - generate it again"),
    );
    assert!(slide.is_some() && reason.is_some() && slide < reason, "{why}");
    assert_eq!(path_of(&world, &mut h), Ok((15.0, 100.0)), "generated again: no room with the drill");
    let why = post_of(&world).map(|_| String::new()).unwrap_or_else(|e| e);
    assert!(!why.contains("the program spans") && !why.contains("its clearance went"), "{why}");
}

/// A slide that is too short for a setup whose probe no stock raised has no
/// reason of this change.
#[test]
fn a_refusal_of_the_slide_has_no_reason_where_no_stock_raised_the_probe() {
    let (world, mut h) = a_deep_drill_after_the_probe();
    clearance(&world, &mut h, 336.0);
    assert_eq!(path_of(&world, &mut h), Ok((15.0, 336.0)));
    h.execute(&world, GenerateOperation::new(&world, "Drill2").expect("generates"));
    let why = post_of(&world).expect_err("the span is 346 of 336.55");
    assert!(why.contains("the program spans 346.000 mm in Z") && !why.contains("its clearance went"), "{why}");
}

fn zero_at(world: &World, h: &mut History, z: f64) {
    zero_of(world, h, "Setup3", z);
}

fn zero_of(world: &World, h: &mut History, setup: &str, z: f64) {
    let at = camcraft_app::schema::Location { pos: Point3::new(0.0, 0.0, z), ..Default::default() };
    h.execute(world, SetWcsOrigin::for_setup(world, Some(setup), at).expect("a zero"));
}

/// The reason in a refusal of the slide states heights as the program does: from
/// the zero of the work offset. With the zero 20 over the table, the stock of 311
/// stands to Z291 and the probe goes to Z316.
#[test]
fn the_reason_of_the_slide_states_heights_from_the_zero_of_the_work_offset() {
    let (world, mut h) = a_deep_drill_after_the_probe();
    zero_of(&world, &mut h, "Setup2", 20.0);
    clearance(&world, &mut h, 100.0);
    assert_eq!(path_of(&world, &mut h), Ok((15.0, 336.0)));
    h.execute(&world, GenerateOperation::new(&world, "Drill2").expect("generates"));
    let why = post_of(&world).expect_err("the span is past the slide");
    assert!(why.contains("the program spans") && why.contains("ProbeWCS1: its clearance went 25 over the stock beside its block, which stands to Z291.000: to Z316.000, which is part of the Z span of its setup - generate it again"), "{why}");
}

/// The reason is for the setup that the slide law refuses. Setup2 has a raised
/// probe and its span is in the slide. Setup3 has no probe, and two drills whose
/// span is 363 of 336.55: the probe of Setup2 is not named.
#[test]
fn the_reason_of_the_slide_names_no_probe_of_a_setup_that_fits() {
    let (world, mut h) = same_hold([80.0, 80.0, 311.5], Some(311.0), [60.0, 90.0, 15.0]);
    low_ceiling(&world, &mut h);
    clearance(&world, &mut h, 100.0);
    assert_eq!(path_of(&world, &mut h), Ok((15.0, 336.0)));
    next(&world, &mut h, "Setup2", "Setup3", Some(StockSource::Own));
    block(&world, &mut h, "Setup3", [60.0, 90.0, 15.0]);
    a_short_drill_and_a_high_one(&world, &mut h, ["Drill3", "Drill4"]);
    let why = post_of(&world).expect_err("the span of Setup3 is past the slide");
    assert!(why.contains("setup Setup3: the program spans 363.000 mm in Z") && !why.contains("setup Setup2: the program spans"), "{why}");
    assert!(!why.contains("its clearance went"), "{why}");
}

/// The travel of the machine is stated from the zero of the work offset. With the
/// zero 20 under the table, the Z travel ends at 316.55 over the table: a stock of
/// 290 has room for 25, and a stock of 295 has not.
#[test]
fn the_room_is_counted_from_the_zero_of_the_work_offset() {
    for (beside, goes) in [(290.0, 315.0), (295.0, 15.0 + OVER)] {
        let (world, mut h) = round_the_block(beside, 5.0, true);
        zero_at(&world, &mut h, -20.0);
        let end = camcraft_app::posting::wcs_context(&world, Some("Setup3")).1[2] + 336.55;
        assert!((end - 316.55).abs() < 1e-9, "the travel ends at {end}");
        assert_eq!(path_of(&world, &mut h), Ok((15.0, goes)), "stock {beside}");
    }
}

/// The Z slide carries the search of the probe under its touch too. With the zero
/// 20 over the table the travel is no limit, and the room ends where the gauge
/// line of the lowest point of the search plus the slide ends.
#[test]
fn the_search_under_the_touch_is_in_the_span_of_the_slide() {
    let (world, h) = round_the_block(50.0, 5.0, true);
    drop(h);
    let OpParams::Probe { overtravel, depth, .. } = model::operation_of(&world, &model::find_by_name(&world, "ProbeWCS1").expect("the probe")).expect("op").params else { panic!("a probe") };
    let under = overtravel.abs() + depth.abs() + 1.0;
    let end = 15.0 - under + 336.55;
    assert!(under > 1.5 && end + 20.0 < 336.55 + 20.0 + 15.0, "the search: {under}");
    for (beside, raised) in [(end - OVER - 0.25, true), (end - OVER + 0.25, false)] {
        let (world, mut h) = round_the_block(beside, 5.0, true);
        zero_at(&world, &mut h, 20.0);
        let goes = if raised { beside + OVER } else { 15.0 + OVER };
        let got = path_of(&world, &mut h).expect("the probe");
        assert!(got.0 == 15.0 && (got.1 - goes).abs() < 1e-6, "stock {beside}: {got:?}, not {goes}");
    }
}

/// The span of a setup is the one of its own paths. A drill of Setup1 that goes
/// down to Z8 takes no room from the probe of Setup3.
#[test]
fn a_path_of_another_setup_takes_no_room() {
    let (world, mut h) = round_the_block(308.0, 5.0, true);
    let mut short = catalog_tool("DR-0400");
    short.holder_len = 5.0;
    h.execute(&world, AddTool::new(&world, "DR-SHORT", short).expect("a short drill"));
    let mut hole = one_hole();
    if let OpParams::Drill { holes, .. } = &mut hole {
        (holes[0].xy, holes[0].entry_z, holes[0].floor_z) = (Point2::new(10.0, 10.0), 19.5, 8.0);
    }
    h.execute(&world, ActivateSetup::new(&world, Some("Setup1")).expect("activate"));
    h.execute(&world, CreateOperation::new(&world, "Drill1", "DR-SHORT", SrcRef::Stock, hole).expect("drill"));
    h.execute(&world, GenerateOperation::new(&world, "Drill1").expect("generates"));
    assert_eq!(path_of(&world, &mut h), Ok((15.0, 333.0)), "333 is past 8 + 57 + 336.55 - 70, the room with that drill");
}

/// A work offset whose Z is flipped states Z the other way: its room is not read,
/// and nothing is raised.
#[test]
fn a_work_offset_with_a_flipped_z_gets_the_clearance_of_before() {
    let (world, mut h) = round_the_block(50.0, 5.0, true);
    h.execute(&world, SetWcsFlip::for_setup(&world, Some("Setup3"), [false, false, true]).expect("a flip"));
    assert_eq!(path_of(&world, &mut h), Ok((15.0, 15.0 + OVER)));
}

/// The reason of the stroke is for a Z that is read here. On a machine whose Z is
/// turned the other way the operator gets the numbers of the machine alone.
#[test]
fn a_machine_whose_z_is_inverted_gives_no_reason_of_the_stock() {
    let (world, mut h) = round_the_block(316.0, 100.0, false);
    assert_eq!(path_of(&world, &mut h), Ok((15.0, 341.0)));
    let text = camcraft_app::posting::builtin_machine_text(LOW_CEILING).expect("the machine");
    let mut m = camcraft_app::machine::parse_mch(text).expect("reads");
    m.spindle_max = None;
    narrow(&mut m);
    for z in m.axes.iter_mut().filter(|a| a.name == "Z") {
        z.direction = camcraft_app::machine::AxisDirection::Inverted;
    }
    h.execute(&world, LoadMachine::new(&world, "inverted.mch".into(), Some(m)).expect("mounts"));
    let why = post_of(&world).expect_err("the machine judges it");
    assert!(!why.contains("its clearance went"), "{why}");
}

/// The message states heights as the program does: from the zero of the work
/// offset. The path goes to 325 over the table, which is in the travel from the
/// table and 345 from a zero 20 under it.
#[test]
fn the_reason_of_the_stroke_states_heights_from_the_zero_of_the_work_offset() {
    let (world, mut h) = round_the_block(300.0, 100.0, false);
    zero_at(&world, &mut h, -20.0);
    assert_eq!(path_of(&world, &mut h), Ok((15.0, 325.0)));
    low_ceiling(&world, &mut h);
    let why = post_of(&world).expect_err("345 is past the stroke");
    assert!(why.contains("which stands to Z320.000: to Z345.000, and the Z stroke of this machine ends at 336.550 - set its clearance over that stock and in the stroke, and generate it again"), "{why}");
}

/// Two drills in the block of 15 of the active setup: a short one down to Z3, and
/// one of the catalog with its clearance at 336. The two of them are 363 in Z.
fn a_short_drill_and_a_high_one(world: &World, h: &mut History, names: [&str; 2]) {
    let mut short = catalog_tool("DR-0400");
    short.holder_len = 5.0;
    h.execute(world, AddTool::new(world, "DR-SHORT", short).expect("a short drill"));
    h.execute(world, AddTool::new(world, "DR-0400", catalog_tool("DR-0400")).expect("a drill"));
    for (name, tool, floor, over) in [(names[0], "DR-SHORT", 3.0, 312.0), (names[1], "DR-0400", 13.0, 336.0)] {
        let mut hole = one_hole();
        if let OpParams::Drill { holes, clearance_z, .. } = &mut hole {
            (holes[0].xy, holes[0].entry_z, holes[0].floor_z) = (Point2::new(0.0, 0.0), 15.0, floor);
            *clearance_z = Height::fixed(over);
        }
        h.execute(world, CreateOperation::new(world, name, tool, SrcRef::Stock, hole).expect("drill"));
        h.execute(world, GenerateOperation::new(world, name).expect("generates"));
    }
}

/// A probe with a low clearance of the user goes 25 over its own block. No stock
/// beside it is higher, so a refusal of the slide for its setup does not name it.
#[test]
fn a_probe_at_the_margin_over_its_own_block_gets_no_reason_of_the_stock() {
    let (world, mut h) = same_hold([80.0, 80.0, 15.5], Some(15.0), [60.0, 90.0, 15.0]);
    low_ceiling(&world, &mut h);
    clearance(&world, &mut h, 5.0);
    assert_eq!(path_of(&world, &mut h), Ok((15.0, 40.0)), "25 over its own block of 15");
    h.execute(&world, ActivateSetup::new(&world, Some("Setup2")).expect("activate"));
    a_short_drill_and_a_high_one(&world, &mut h, ["Drill2", "Drill3"]);
    let why = post_of(&world).expect_err("the two drills are past the slide");
    assert!(why.contains("setup Setup2: the program spans 363.000 mm in Z") && !why.contains("its clearance went"), "{why}");
}

/// The reason is for the Z slide only. On a machine whose X slide is too short
/// for the setup, the refusal names X and says nothing of the probe that the
/// stock raised: its height takes no room in X.
#[test]
fn a_refusal_of_another_slide_has_no_reason_of_the_stock() {
    let (world, mut h) = same_hold([80.0, 80.0, 311.5], Some(311.0), [60.0, 90.0, 15.0]);
    let mut m = camcraft_app::machine::parse_mch(camcraft_app::posting::builtin_machine_text("Tormach 770M").expect("the machine")).expect("reads");
    m.spindle_max = None;
    narrow(&mut m);
    m.axes.iter_mut().find(|a| a.name == "X").expect("an X axis").stroke = Some(10.0);
    h.execute(&world, LoadMachine::new(&world, "narrow.mch".into(), Some(m)).expect("mounts"));
    clearance(&world, &mut h, 100.0);
    assert_eq!(path_of(&world, &mut h), Ok((15.0, 336.0)), "the stock of 311 raised it");
    let mut hole = one_hole();
    if let OpParams::Drill { holes, .. } = &mut hole {
        (holes[0].xy, holes[0].entry_z, holes[0].floor_z) = (Point2::new(20.0, 0.0), 15.0, 13.0);
    }
    h.execute(&world, AddTool::new(&world, "DR-0400", catalog_tool("DR-0400")).expect("a drill"));
    h.execute(&world, ActivateSetup::new(&world, Some("Setup2")).expect("activate"));
    h.execute(&world, CreateOperation::new(&world, "Drill2", "DR-0400", SrcRef::Stock, hole).expect("drill"));
    h.execute(&world, GenerateOperation::new(&world, "Drill2").expect("generates"));
    let why = post_of(&world).expect_err("the X slide is 10 long");
    assert!(why.contains("setup Setup2: the program spans") && why.contains("mm in X") && !why.contains("mm in Z"), "{why}");
    assert!(!why.contains("its clearance went"), "{why}");
}
