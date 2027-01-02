//! #8908: the clearance that the user set for the setup probe. Where it is over the
//! stock beside the block of the setup, the program goes to it as before. Where it
//! is under that stock, the probe goes 25 over the stock where the stroke has room.
//! Gate map: covers app::operation::job, app::rest::standing_stock and app::setup_sheet.
//! Provenance: our own blocks, our own numbers.

use super::*;
use camcraft_app::commands::{EditOperationParams, LoadMachine};

#[path = "probe_clearance_each_post.rs"]
mod each_post;

#[path = "probe_clearance_room.rs"]
mod room;

#[path = "probe_clearance_law.rs"]
mod law;

/// Its Z slide goes 336.55 to each side.
const LOW_CEILING: &str = "Tormach 770M";

fn clearance(world: &World, h: &mut History, z: f64) {
    let mut params = model::operation_of(world, &model::find_by_name(world, "ProbeWCS1").expect("the probe")).expect("op").params;
    if let OpParams::Probe { clearance_z, .. } = &mut params {
        *clearance_z = Height::fixed(z);
    }
    h.execute(world, EditOperationParams::new(world, "ProbeWCS1", params).expect("a clearance"));
}

/// A block of 80 x 80 x `beside` round the block of 40 x 40 x 15 of the probe.
fn round_the_block(beside: f64, z: f64, machine: bool) -> (World, History) {
    let (world, mut h) = behind_an_empty_setup([80.0, 80.0, beside], [40.0, 40.0, 15.0]);
    if machine {
        low_ceiling(&world, &mut h);
    } else {
        high_ceiling(&world, &mut h);
    }
    clearance(&world, &mut h, z);
    (world, h)
}

/// 10 over the stock is less than the margin of the probe, and there is no stroke
/// for more. The program is right, and it posts as it did.
#[test]
fn a_clearance_over_the_stock_beside_is_kept() {
    let mut bad = Vec::new();
    for (beside, z, machine) in [(312.0, 330.0, true), (316.0, 330.0, true), (320.0, 330.0, true), (312.0, 336.0, true), (316.0, 336.0, true), (320.0, 336.0, true), (50.0, 60.0, false), (50.0, 74.0, false)] {
        let (world, mut h) = round_the_block(beside, z, machine);
        let got = path_of(&world, &mut h);
        let way = post_of(&world).map(|_| posted_way(&world));
        if got != Ok((15.0, z)) || way != Ok(["G00 X0. Y0.".to_owned(), format!("G00 G43 H01 Z{z}.")]) {
            bad.push(format!("{beside} beside, clearance {z}: {got:?}, {way:?}"));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// The boundary is the one of the law of the first rapid. It holds a start under
/// the stock, and one on it, where the rounded number of the program can go under
/// it (#9272): these go 25 over the stock. A start that the law does not hold
/// stays as the user set it.
#[test]
fn a_clearance_that_the_law_holds_is_raised_and_one_that_it_does_not_hold_is_kept() {
    let mut bad = Vec::new();
    for (z, high) in [(5.0, 75.0), (49.0, 75.0), (49.99, 75.0), (49.9985, 75.0), (50.0, 75.0), (50.001, 75.0), (50.0019, 75.0), (50.0021, 50.0021), (50.01, 50.01), (75.0, 75.0), (75.01, 75.01)] {
        let (world, mut h) = round_the_block(50.0, z, false);
        let got = path_of(&world, &mut h);
        if got != Ok((15.0, high)) {
            bad.push(format!("clearance {z}: {got:?}, not {high}"));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// The Face took the block down to 49.5. A clearance of 49.8 is under the uncut
/// block, and over the level face that stands.
#[test]
fn a_clearance_over_the_faced_stock_is_kept() {
    let (world, mut h) = same_hold([60.0, 60.0, 50.0], Some(49.5), [40.0, 40.0, 15.0]);
    for (z, high) in [(49.8, 49.8), (49.4, 49.5 + OVER)] {
        clearance(&world, &mut h, z);
        assert_eq!(path_of(&world, &mut h), Ok((15.0, high)), "clearance {z}");
    }
}

/// The clearance is in the stock of 316, and 25 over that stock is not in the
/// stroke: the path keeps the clearance that the user set, and the post judges its
/// first rapid. A clearance over the stock is kept as it is, and it posts.
#[test]
fn a_probe_with_no_stroke_over_the_stock_keeps_the_clearance_of_the_user() {
    let (world, mut h) = round_the_block(316.0, 100.0, true);
    assert_eq!(path_of(&world, &mut h), Ok((15.0, 100.0)));
    clearance(&world, &mut h, 330.0);
    assert_eq!(path_of(&world, &mut h), Ok((15.0, 330.0)));
    assert_eq!(posted_way(&world), ["G00 X0. Y0.", "G00 G43 H01 Z330."]);
}

fn low_ceiling(world: &World, h: &mut History) {
    let text = camcraft_app::posting::builtin_machine_text(LOW_CEILING).expect("the machine");
    let mut m = camcraft_app::machine::parse_mch(text).expect("reads");
    m.spindle_max = None; // the end mill of Setup1 is faster
    narrow(&mut m);
    h.execute(world, LoadMachine::new(world, "low.mch".into(), Some(m)).expect("mounts"));
}

/// A spindle that goes down beside each block here. With none stated, no probe is raised over
/// a block that is higher than the nose.
fn narrow(m: &mut camcraft_app::machine::Machine) {
    (m.spindle_d, m.spindle_len) = (Some(20.0), Some(400.0));
}

/// A large mill with such a spindle, and room for each height here.
fn high_ceiling(world: &World, h: &mut History) {
    let text = camcraft_app::posting::builtin_machine_text("Doosan DNM 5700").expect("the machine");
    let mut m = camcraft_app::machine::parse_mch(text).expect("reads");
    m.spindle_max = None;
    narrow(&mut m);
    h.execute(world, LoadMachine::new(world, "high.mch".into(), Some(m)).expect("mounts"));
}

/// The path was made on a machine with room, 25 over the stock of 316. On one whose
/// stroke ends under it, the operator reads why, before the numbers of the stroke.
/// A new path has no room for 25 either, so the advice is a clearance between the
/// stock and the end of the stroke: with one, the program posts.
#[test]
fn a_path_over_the_stock_that_is_past_a_new_stroke_is_held_with_advice_that_works() {
    let (world, mut h) = round_the_block(316.0, 100.0, false);
    assert_eq!(path_of(&world, &mut h), Ok((15.0, 341.0)));
    low_ceiling(&world, &mut h);
    let why = post_of(&world).expect_err("341 is past the stroke");
    let reason = "ProbeWCS1: its clearance went 25 over the stock beside its block, which stands to Z316.000: to Z341.000, and the Z stroke of this machine ends at 336.550 - set its clearance over that stock and in the stroke, and generate it again";
    let (at, numbers) = (why.find(reason), why.find("reaches 341.000 in Z"));
    assert!(at.is_some() && numbers.is_some() && at < numbers, "{why}");
    assert_eq!(path_of(&world, &mut h), Ok((15.0, 100.0)), "generated again with no room: the clearance of the user");
    clearance(&world, &mut h, 330.0);
    assert_eq!(path_of(&world, &mut h), Ok((15.0, 330.0)));
    assert_eq!(posted_way(&world), ["G00 X0. Y0.", "G00 G43 H01 Z330."]);
}

/// The stroke of the new machine ends under the stock itself: no clearance of the
/// user helps, and the message says so.
#[test]
fn a_path_over_stock_that_is_past_a_new_stroke_says_that_there_is_no_stroke() {
    let (world, mut h) = round_the_block(340.0, 100.0, false);
    assert_eq!(path_of(&world, &mut h), Ok((15.0, 365.0)));
    low_ceiling(&world, &mut h);
    let why = post_of(&world).expect_err("365 is past the stroke");
    assert!(why.contains("which stands to Z340.000: to Z365.000, and the Z stroke of this machine ends at 336.550 - this machine has no stroke over that stock"), "{why}");
}

/// A clearance that the user set past the stroke is not one that the stock raised:
/// the operator reads the numbers of the stroke, and no reason of this change.
#[test]
fn a_clearance_of_the_user_past_the_stroke_has_no_reason_of_the_stock() {
    let (world, mut h) = round_the_block(316.0, 340.0, true);
    assert_eq!(path_of(&world, &mut h), Ok((15.0, 340.0)));
    let why = post_of(&world).expect_err("340 is past the stroke");
    assert!(why.contains("reaches 340.000 in Z") && !why.contains("its clearance went"), "{why}");
}

/// The Z stroke judges the span of a setup at the gauge line: the tip and the length
/// of the tool. The probe is 70 long. A drill of its setup that is 57 long goes
/// down to Z3: the room of the probe ends at 3 + 57 + 336.55 - 70, which is 10
/// under the end of the Z travel. Stock that is 25.5 under that end: the probe goes
/// over it, and the stroke has room for it. Stock that is 24.5 under it: the
/// clearance of before.
#[test]
fn a_clearance_whose_span_is_past_the_z_stroke_is_not_raised() {
    let probe = catalog_tool("PRB-0400");
    let mut short = catalog_tool("DR-0400");
    short.holder_len = 5.0;
    let end = 3.0 + (short.flute_len + short.shank_len + short.holder_len) + 336.55 - (probe.flute_len + probe.shank_len + probe.holder_len);
    assert!((end - 326.55).abs() < 1e-9, "the tools of the catalog: {end}");
    for (under, goes) in [(25.5, end - 0.5), (24.5, 15.0 + OVER)] {
        let (world, mut h) = round_the_block(end - under, 5.0, true);
        h.execute(&world, camcraft_app::commands::AddTool::new(&world, "DR-SHORT", short.clone()).expect("a short drill"));
        let mut hole = one_hole();
        if let OpParams::Drill { holes, .. } = &mut hole {
            (holes[0].xy, holes[0].entry_z, holes[0].floor_z) = (Point2::new(10.0, 10.0), 15.0, 3.0);
        }
        h.execute(&world, ActivateSetup::new(&world, Some("Setup3")).expect("activate"));
        h.execute(&world, CreateOperation::new(&world, "Drill3", "DR-SHORT", SrcRef::Stock, hole).expect("drill"));
        h.execute(&world, GenerateOperation::new(&world, "Drill3").expect("generates"));
        let low = moves(&world, "Drill3").iter().map(|m| m.to.z).fold(f64::INFINITY, f64::min);
        assert!((low - 3.0).abs() < 1e-9, "the drill goes down to {low}");
        let (touch, top) = path_of(&world, &mut h).expect("the probe");
        assert!(touch == 15.0 && (top - goes).abs() < 1e-6, "stock {under} under the end of the room: {top}, not {goes}");
        // The drill goes into the model of this fixture: that holds the post, and
        // no law of the stroke does.
        let why = post_of(&world).expect_err("the drill is in the model");
        assert!(why.contains("gouge") && !why.contains("stroke"), "{why}");
    }
}

/// A machine whose Z is turned the other way judges its travel in a way that is
/// not read here: nothing is raised on it.
#[test]
fn a_machine_whose_z_is_inverted_gets_the_clearance_of_before() {
    let (world, mut h) = behind_an_empty_setup([80.0, 80.0, 50.0], [40.0, 40.0, 15.0]);
    let text = camcraft_app::posting::builtin_machine_text(LOW_CEILING).expect("the machine");
    let mut m = camcraft_app::machine::parse_mch(text).expect("reads");
    m.spindle_max = None;
    for z in m.axes.iter_mut().filter(|a| a.name == "Z") {
        z.direction = camcraft_app::machine::AxisDirection::Inverted;
    }
    h.execute(&world, LoadMachine::new(&world, "inverted.mch".into(), Some(m)).expect("mounts"));
    clearance(&world, &mut h, 5.0);
    assert_eq!(path_of(&world, &mut h), Ok((15.0, 15.0 + OVER)));
}

/// A clearance of 5 is under the block of the probe: it gets the margin over that
/// block, 15 + 25, as before. That is over the stock of 20 beside it, so it stays.
#[test]
fn a_low_clearance_of_the_user_has_the_margin_over_its_block() {
    let (world, mut h) = same_hold([60.0, 60.0, 20.0], None, [40.0, 40.0, 15.0]);
    clearance(&world, &mut h, 5.0);
    assert_eq!(path_of(&world, &mut h), Ok((15.0, 15.0 + OVER)));
}

/// The ridge of a tilted block, with a Face of 1 over all of it before the tilt.
/// After a tilted turn the law of the first rapid judges the uncut block (#9330):
/// a clearance under its ridge is held, also over what the Face left. For that law
/// the uncut block is over the touch on the face that was cut, so the clearance
/// stays, and the post refuses it.
#[test]
fn a_clearance_under_the_ridge_that_the_law_reads_stays_where_a_face_took_the_top() {
    let tilted = |cut: Option<f64>| {
        let (world, mut h) = two(None, StockSource::FromPrevious);
        off(&world, &mut h);
        block(&world, &mut h, "Setup1", [60.0, 160.0, 20.0]);
        match cut {
            Some(z) => h.execute(&world, CreateOperation::new(&world, "Face1", "EM-0400-2FL", SrcRef::Stock, face(z, 45.0)).expect("face")),
            None => {
                add_tool(&world, &mut h, "DR-0400");
                h.execute(&world, CreateOperation::new(&world, "Drill1", "DR-0400", SrcRef::Stock, hole_at_20()).expect("drill"));
            }
        }
        h.execute(&world, GenerateOperation::new(&world, if cut.is_some() { "Face1" } else { "Drill1" }).expect("generates"));
        h.execute(&world, ImportModel::from_mesh("part", small_model(5.0)));
        h.execute(&world, AlignPartToSetup::angles(&world, "Setup2", [30.0, 0.0, 0.0]).expect("tilt"));
        pick(&world, &mut h, "Setup2", StockSource::FromPrevious);
        h.execute(&world, SetSetupProbeWorkOffset::new(&world, Some("Setup2"), true).expect("the probe"));
        (world, h)
    };
    // The ridge of the uncut block, from the same job with a hole and no Face.
    let (whole, _) = tilted(None);
    let ridge = camcraft_app::setup_stock::effective_stock_aabb(&whole, Some("Setup2")).expect("the stock").max.z;
    // The Face took 1 square to the top, which is 0.866 in Z at 30 degrees.
    let stands = ridge - 30.0_f64.to_radians().cos();
    let (world, mut h) = tilted(Some(19.0));
    for (z, free) in [(ridge + 0.2, true), (ridge - 0.2, false), (stands + 0.3, false), (stands - 0.3, false)] {
        clearance(&world, &mut h, z);
        let (touch, top) = path_of(&world, &mut h).expect("the probe");
        assert_eq!(top, z.max(touch + OVER), "ridge {ridge}, stands to {stands}, clearance {z}");
        let held = post_of(&world).err().filter(|why| why.contains("ProbeWCS1: the first rapid"));
        assert_eq!(held.is_none(), free, "clearance {z}: {held:?}");
    }
}

/// The block round a model goes with it when the part is turned: no operation cut
/// it away. The probe of the turned setup has 27.5 + 25. A block of 80 stands to
/// 47.5 there, under that. One of 120 stands to 67.5, and it is over the touch on
/// the side of the model: the clearance stays, and the post refuses it.
#[test]
fn the_block_round_a_model_is_read_as_the_part_is_turned() {
    for (side, posts) in [(80.0, true), (120.0, false)] {
        let (world, mut h) = behind_an_empty_setup([side, side, 50.0], B20);
        model_block(&world, &mut h, "Setup3", "blank", small_model(15.0));
        h.execute(&world, SetSetupProbeWorkOffset::new(&world, Some("Setup3"), false).expect("off"));
        next(&world, &mut h, "Setup3", "Setup4", None);
        h.execute(&world, AlignPartToSetup::angles(&world, "Setup4", [90.0, 0.0, 0.0]).expect("on its side"));
        pick(&world, &mut h, "Setup4", StockSource::FromPrevious);
        probe_in(&world, &mut h, "Setup4", 3);
        let (touch, top) = path_of(&world, &mut h).expect("the probe");
        assert!((touch - 27.5).abs() < 1e-6 && (top - 52.5).abs() < 1e-6, "a block of {side}: touches {touch}, clearance {top}");
        let held = post_of(&world).err().filter(|why| why.contains("ProbeWCS1: the first rapid"));
        assert_eq!(held.is_none(), posts, "a block of {side}: {held:?}");
    }
}

/// A long block, tilted: its ridge is an edge, and a grid reads the middle of a
/// column beside that edge. A clearance between the two is in the stock. The touch is on
/// the slanted face, so the probe is not raised, and the post refuses it.
#[test]
fn a_clearance_just_under_the_ridge_of_a_tilted_stock_stays_and_is_refused() {
    let (world, mut h) = two(None, StockSource::FromPrevious);
    off(&world, &mut h);
    block(&world, &mut h, "Setup1", [60.0, 160.0, 20.0]);
    add_tool(&world, &mut h, "DR-0400");
    h.execute(&world, CreateOperation::new(&world, "Drill1", "DR-0400", SrcRef::Stock, hole_at_20()).expect("drill"));
    h.execute(&world, GenerateOperation::new(&world, "Drill1").expect("generates"));
    h.execute(&world, ImportModel::from_mesh("part", small_model(5.0)));
    h.execute(&world, AlignPartToSetup::angles(&world, "Setup2", [30.0, 0.0, 0.0]).expect("tilt"));
    pick(&world, &mut h, "Setup2", StockSource::FromPrevious);
    h.execute(&world, SetSetupProbeWorkOffset::new(&world, Some("Setup2"), true).expect("the probe"));
    let ridge = camcraft_app::setup_stock::effective_stock_aabb(&world, Some("Setup2")).expect("the stock").max.z;
    for (z, free) in [(ridge - 0.02, false), (ridge + 0.02, true)] {
        clearance(&world, &mut h, z);
        let (_, top) = path_of(&world, &mut h).expect("the probe");
        assert!((top - z).abs() < 1e-6, "ridge {ridge}, clearance {z}: {top}");
        let held = post_of(&world).err().filter(|why| why.contains("ProbeWCS1: the first rapid"));
        assert_eq!(held.is_none(), free, "ridge {ridge}, clearance {z}: {held:?}");
    }
}

/// The operator reads the height that the program goes to.
#[test]
fn the_setup_sheet_prints_the_clearance_of_the_program() {
    let cell = |world: &World| {
        let sheet = camcraft_app::setup_sheet::render(world, Some("Setup3")).expect("the sheet");
        let row = sheet.lines().find(|l| l.contains("ProbeWCS1") && l.contains("PRB-0400")).expect("the row of the probe").to_owned();
        let cells: Vec<f64> = row.split_whitespace().rev().take(4).filter_map(|c| c.parse().ok()).collect();
        *cells.last().unwrap_or_else(|| panic!("no height: {row}"))
    };
    for (z, high) in [(5.0, 75.0), (60.0, 60.0)] {
        let (world, mut h) = round_the_block(50.0, z, false);
        assert_eq!(cell(&world), z, "no path yet: the height of the operation");
        assert_eq!(path_of(&world, &mut h), Ok((15.0, high)));
        assert_eq!(posted_way(&world)[1], format!("G00 G43 H01 Z{high}."));
        assert_eq!(cell(&world), high, "clearance {z}");
        // A path that is stale is no program: the height of the operation again.
        clearance(&world, &mut h, 6.0);
        assert_eq!(cell(&world), 6.0, "clearance {z}, then 6 with a stale path");
    }
}
