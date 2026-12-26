//! #8908: the clearance that the user set for the setup probe. Where it is over the
//! stock beside the block of the setup, the program goes to it as before. Where it
//! is in that stock, the probe goes 25 over the stock, or the program is held.
//! Gate map: covers app::operation::job, app::rest::standing_stock and app::setup_sheet.
//! Provenance: our own blocks, our own numbers.

use super::*;
use camcraft_app::commands::{EditOperationParams, LoadMachine};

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
        let text = camcraft_app::posting::builtin_machine_text(LOW_CEILING).expect("the machine");
        let mut m = camcraft_app::machine::parse_mch(text).expect("reads");
        m.spindle_max = None; // the end mill of Setup1 is faster
        h.execute(&world, LoadMachine::new(&world, "low.mch".into(), Some(m)).expect("mounts"));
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
        if got != Ok((15.0, z)) || way != Ok([format!("G00 G43 H01 Z{z}."), format!("G00 X0. Y0. Z{z}.")]) {
            bad.push(format!("{beside} beside, clearance {z}: {got:?}, {way:?}"));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// The boundary. A program states 0.001 mm or 0.0001 in, so a clearance that is
/// 1e-6 over the stock is on it.
#[test]
fn a_clearance_in_the_stock_beside_or_on_it_is_raised() {
    let mut bad = Vec::new();
    for (z, high) in [(5.0, 75.0), (49.0, 75.0), (50.0 - 1e-6, 75.0), (50.0, 75.0), (50.0 + 1e-6, 75.0), (50.001, 75.0), (50.01, 50.01), (75.0, 75.0), (75.01, 75.01)] {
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
/// stroke. The program is held, and the user reads the reason.
#[test]
fn a_probe_with_no_stroke_over_the_stock_is_held_by_name() {
    let (world, mut h) = round_the_block(316.0, 100.0, true);
    assert_eq!(path_of(&world, &mut h), Ok((15.0, 341.0)));
    let why = post_of(&world).expect_err("Z100 is in the stock");
    let reason = "ProbeWCS1: the stock in its setup stands to Z316.000 and the probe goes 25 over it, but the Z stroke ends at 336.550 - set its clearance over that stock and in the stroke";
    assert!(why.contains(reason) && why.contains("reaches 341.000 in Z"), "{why}");
    clearance(&world, &mut h, 330.0);
    assert_eq!(path_of(&world, &mut h), Ok((15.0, 330.0)));
    assert_eq!(posted_way(&world), ["G00 G43 H01 Z330.", "G00 X0. Y0. Z330."]);
}

/// The block round a model goes with it when the part is turned: no operation cut
/// it away. The probe of the turned setup has 27.5 + 25. A block of 80 stands to
/// 47.5 there, under that. One of 120 stands to 67.5.
#[test]
fn the_block_round_a_model_is_read_as_the_part_is_turned() {
    for (side, high) in [(80.0, 52.5), (120.0, 67.5 + OVER)] {
        let (world, mut h) = behind_an_empty_setup([side, side, 50.0], B20);
        model_block(&world, &mut h, "Setup3", "blank", small_model(15.0));
        h.execute(&world, SetSetupProbeWorkOffset::new(&world, Some("Setup3"), false).expect("off"));
        next(&world, &mut h, "Setup3", "Setup4", None);
        h.execute(&world, AlignPartToSetup::angles(&world, "Setup4", [90.0, 0.0, 0.0]).expect("on its side"));
        pick(&world, &mut h, "Setup4", StockSource::FromPrevious);
        probe_in(&world, &mut h, "Setup4", 3);
        let (touch, top) = path_of(&world, &mut h).expect("the probe");
        assert!((touch - 27.5).abs() < 1e-6 && (top - high).abs() < 1e-6, "a block of {side}: touches {touch}, clearance {top}, not {high}");
    }
}

/// A long block, tilted: its ridge is an edge, and a grid reads the middle of a
/// column beside that edge. A clearance between the two is in the stock.
#[test]
fn a_clearance_just_under_the_ridge_of_a_tilted_stock_is_raised() {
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
    for (z, high) in [(ridge - 0.02, ridge + OVER), (ridge + 0.02, ridge + 0.02)] {
        clearance(&world, &mut h, z);
        let (_, top) = path_of(&world, &mut h).expect("the probe");
        assert!((top - high).abs() < 1e-6, "ridge {ridge}, clearance {z}: {top}, not {high}");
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
        assert_eq!(posted_way(&world)[0], format!("G00 G43 H01 Z{high}."));
        assert_eq!(cell(&world), high, "clearance {z}");
    }
}
