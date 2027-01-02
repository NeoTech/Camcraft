//! #8908: the setup probe goes to its clearance, and across at that height, over
//! all the stock that stands in the setup. The clearance was from the own block
//! of the setup, and higher stock can stand beside that block.
//! Gate map: covers app::operation::job and app::rest::standing_stock.
//! Provenance: our own blocks, our own numbers.

use super::*;
use camcraft_app::geometry::{Mesh, cube};

type Size = [f64; 3];
const B20: Size = [60.0, 60.0, 20.0];
/// The margin of the setup probe over the stock.
const OVER: f64 = 25.0;

fn block(world: &World, h: &mut History, setup: &str, [dx, dy, dz]: Size) {
    h.execute(world, ActivateSetup::new(world, Some(setup)).expect("activate"));
    box_stock(world, h, dx, dy, dz);
}

/// `setup` gets a stock from the mesh `blank`.
fn model_block(world: &World, h: &mut History, setup: &str, name: &str, blank: Mesh) {
    h.execute(world, ImportModel::from_mesh(name, blank));
    h.execute(world, ActivateSetup::new(world, Some(setup)).expect("activate"));
    h.execute(world, SetStock::new(world, StockShape::FromModel { source: name.into() }, Default::default()).expect("a stock from a model"));
}

fn small_model(dz: f64) -> Mesh {
    cube(Point3::new(-20.0, -20.0, 0.0), Point3::new(20.0, 20.0, dz))
}

/// Setup1 on `first`, with a Face to `cut`; Setup2 in the same hold with a block
/// of its own and the probe.
fn same_hold(first: Size, cut: Option<f64>, own: Size) -> (World, History) {
    let (world, mut h) = two(None, StockSource::Own);
    block(&world, &mut h, "Setup1", first);
    if let Some(z) = cut {
        h.execute(&world, CreateOperation::new(&world, "Face1", "EM-0400-2FL", SrcRef::Stock, face(z, first[2] + OVER)).expect("face"));
        h.execute(&world, GenerateOperation::new(&world, "Face1").expect("generates"));
    }
    block(&world, &mut h, "Setup2", own);
    (world, h)
}

/// Setup1 (a block of 20, a Face to 19.5), Setup2 (turned, the block `second`, no
/// operation), Setup3 (the hold of Setup2, the block `own`, the probe).
fn behind_an_empty_setup(second: Size, own: Size) -> (World, History) {
    let (world, mut h) = two(Some(19.5), StockSource::FromPrevious);
    turned(&world, &mut h, StockSource::Own);
    next(&world, &mut h, "Setup2", "Setup3", None);
    block(&world, &mut h, "Setup3", own);
    probe_in(&world, &mut h, "Setup3", 2);
    block(&world, &mut h, "Setup2", second);
    (world, h)
}

fn probe_in(world: &World, h: &mut History, setup: &str, offset: usize) {
    h.execute(world, SetSetupWorkOffset::new(world, setup, Some(offset)).expect("a work offset"));
    h.execute(world, SetSetupProbeWorkOffset::new(world, Some(setup), true).expect("the probe"));
}

/// The touch of the probe and its clearance: the lowest and the highest point.
fn path_of(world: &World, h: &mut History) -> Result<(f64, f64), String> {
    h.execute(world, GenerateOperation::new(world, "ProbeWCS1").map_err(|e| e.to_string())?);
    let zs: Vec<f64> = moves(world, "ProbeWCS1").iter().flat_map(|m| [m.from.z, m.to.z]).collect();
    Ok((zs.iter().copied().fold(f64::INFINITY, f64::min), zs.iter().copied().fold(f64::NEG_INFINITY, f64::max)))
}

/// The first two rapids of the probe, as Fanuc has them. Its setup has a new work offset, so
/// they are the one across, which states no Z and is at the lift height of the machine, and
/// then the one down (#9963).
fn posted_way(world: &World) -> [String; 2] {
    let text = post_of(world).expect("posts");
    let probe = text.split("(OPERATION: ProbeWCS1").nth(1).expect("the probe is posted");
    let (before, _) = probe.split_once("\nG00").expect("a rapid");
    let after_the_tool = before.split_once(" M6").expect("the probe is loaded").1;
    assert!(after_the_tool.contains("\nG91 G28 Z0\n"), "no lift before the way across: {probe}");
    let mut rapids = probe.lines().filter(|l| l.starts_with("G00")).map(str::to_owned);
    [rapids.next().expect("across"), rapids.next().expect("down")]
}

/// The case of the issue: 58 stands round a block of 15.
#[test]
fn the_probe_is_over_the_higher_stock_of_the_setup_before_it() {
    let (world, mut h) = same_hold([60.0, 60.0, 60.0], Some(58.0), [40.0, 40.0, 15.0]);
    assert_eq!(path_of(&world, &mut h), Ok((15.0, 58.0 + OVER)));
    assert!((top(&world, "Setup2") - 58.0).abs() < 1e-6, "the simulation");
    assert_eq!(posted(&world), Ok(15.0), "the height of the work offset stays");
    assert_eq!(posted_way(&world), ["G00 X0. Y0.", "G00 G43 H01 Z83."]);
}

/// The measured case: the block of 80 x 80 x 50 is in a setup with no operation.
/// The posted rapids were at Z45, in that block.
#[test]
fn the_posted_way_is_over_the_block_of_an_empty_setup() {
    let (world, mut h) = behind_an_empty_setup([80.0, 80.0, 50.0], B20);
    assert_eq!(path_of(&world, &mut h), Ok((20.0, 50.0 + OVER)));
    assert!((top(&world, "Setup3") - 50.0).abs() < 1e-6, "the simulation");
    assert_eq!(posted_way(&world), ["G00 X0. Y0.", "G00 G43 H01 Z75."]);
}

/// The next setup takes what the clip left: the low middle and the high rim.
#[test]
fn a_carried_stock_with_a_high_rim_is_cleared() {
    let (world, mut h) = same_hold([60.0, 60.0, 60.0], Some(58.0), [40.0, 40.0, 15.0]);
    off(&world, &mut h);
    third(&world, &mut h);
    assert_eq!(path_of(&world, &mut h), Ok((15.0, 58.0 + OVER)));
}

/// [`one_hole`] from the floor of the blank.
fn hole_at_20() -> OpParams {
    let mut hole = one_hole();
    if let OpParams::Drill { holes, .. } = &mut hole {
        holes[0].entry_z = 20.0;
    }
    hole
}

/// A blank with a floor of 20 and a rim of 60: the middle is not its top. Here no
/// clip is on the way, and the rest chain has the stock.
#[test]
fn a_carried_blank_with_a_low_middle_is_cleared_over_its_rim() {
    let (world, mut h) = two(None, StockSource::FromPrevious);
    let wall = |x0: f64, y0: f64, x1: f64, y1: f64, z: f64| cube(Point3::new(x0, y0, 0.0), Point3::new(x1, y1, z));
    let parts = [wall(-20.0, -20.0, 20.0, 20.0, 20.0), wall(-30.0, -30.0, 30.0, -20.0, 60.0), wall(-30.0, 20.0, 30.0, 30.0, 60.0), wall(-30.0, -20.0, -20.0, 20.0, 60.0), wall(20.0, -20.0, 30.0, 20.0, 60.0)];
    let cup = Mesh::from_facets(parts.iter().flat_map(|m| m.facets.iter().copied()).collect());
    model_block(&world, &mut h, "Setup1", "cup", cup);
    add_tool(&world, &mut h, "DR-0400");
    h.execute(&world, CreateOperation::new(&world, "Drill1", "DR-0400", SrcRef::Stock, hole_at_20()).expect("drill"));
    h.execute(&world, GenerateOperation::new(&world, "Drill1").expect("generates"));
    assert_eq!(path_of(&world, &mut h), Ok((20.0, 60.0 + OVER)));
}

/// A stock from a model, inside the block of the setup before it. The clip takes
/// the model as what stands, and the block stands round it.
#[test]
fn the_block_round_a_model_is_cleared() {
    let mut bad = Vec::new();
    for after in [None, Some(StockSource::Own), Some(StockSource::FromPrevious)] {
        let (world, mut h) = behind_an_empty_setup([80.0, 80.0, 50.0], B20);
        model_block(&world, &mut h, "Setup3", "blank", small_model(15.0));
        if let Some(source) = after {
            h.execute(&world, SetSetupProbeWorkOffset::new(&world, Some("Setup3"), false).expect("off"));
            next(&world, &mut h, "Setup3", "Setup4", Some(source));
            probe_in(&world, &mut h, "Setup4", 3);
        }
        let got = path_of(&world, &mut h);
        if got != Ok((15.0, 50.0 + OVER)) {
            bad.push(format!("Setup4 {after:?}: {got:?}"));
        }
        // That block is in no simulation, so it is not in the stamp: a path from
        // before #8908 is not stale. The next path is over the block as it is then.
        block(&world, &mut h, "Setup2", [80.0, 80.0, 60.0]);
        if status(&world, "ProbeWCS1") != OpStatus::Ok || path_of(&world, &mut h) != Ok((15.0, 60.0 + OVER)) {
            bad.push(format!("Setup4 {after:?}: a higher block, {:?}", path_of(&world, &mut h)));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// A new block in another hold: the block round the model is off the machine.
#[test]
fn a_block_that_is_gone_does_not_raise_the_probe() {
    let (world, mut h) = behind_an_empty_setup([80.0, 80.0, 50.0], B20);
    model_block(&world, &mut h, "Setup3", "blank", small_model(15.0));
    h.execute(&world, SetSetupProbeWorkOffset::new(&world, Some("Setup3"), false).expect("off"));
    next(&world, &mut h, "Setup3", "Setup4", None);
    h.execute(&world, AlignPartToSetup::angles(&world, "Setup4", [0.0, 0.0, 180.0]).expect("another hold"));
    pick(&world, &mut h, "Setup4", StockSource::Own);
    block(&world, &mut h, "Setup4", B20);
    probe_in(&world, &mut h, "Setup4", 3);
    assert_eq!(path_of(&world, &mut h), Ok((20.0, 20.0 + OVER)));
}

/// With nothing higher beside the block, the clearance is the one that it was, and
/// a higher clearance of the user stays.
#[test]
fn with_no_higher_stock_the_clearance_stays() {
    for (first, cut, own, touch) in [(B20, None, B20, 20.0), (B20, Some(19.5), B20, 19.5), ([60.0, 60.0, 15.0], Some(14.5), B20, 14.5), ([60.0, 60.0, 25.0], Some(19.0), B20, 19.0)] {
        let (world, mut h) = same_hold(first, cut, own);
        assert_eq!(path_of(&world, &mut h), Ok((touch, 20.0 + OVER)), "{first:?} cut to {cut:?}, own {own:?}");
    }
    let (world, mut h) = same_hold([60.0, 60.0, 60.0], None, [40.0, 40.0, 15.0]);
    let mut params = model::operation_of(&world, &model::find_by_name(&world, "ProbeWCS1").expect("the probe")).expect("op").params;
    if let OpParams::Probe { clearance_z, .. } = &mut params {
        *clearance_z = Height::fixed(120.0);
    }
    h.execute(&world, camcraft_app::commands::EditOperationParams::new(&world, "ProbeWCS1", params).expect("a higher clearance"));
    assert_eq!(path_of(&world, &mut h), Ok((15.0, 120.0)));
}

/// Each pair of blocks in Setup2 and Setup3, with and without a Setup4 after them:
/// the clearance is over the highest stock of the simulation, and it is the one
/// that it was when nothing is higher than the stock that is touched. In 3 rows
/// the clearance of before, 25 over the own block of 25, is on the block of 50
/// beside it: the law of the first rapid holds that start (#9272), so it goes 25
/// over the block.
#[test]
fn the_clearance_is_over_the_stock_of_the_simulation_for_each_pair_of_blocks() {
    let sizes = [[60.0, 60.0, 15.0], B20, [80.0, 80.0, 50.0], [40.0, 40.0, 25.0]];
    let (mut bad, mut rows, mut raised) = (Vec::new(), 0, 0);
    for (second, own) in sizes.into_iter().flat_map(|a| sizes.map(|b| (a, b))) {
        for after in [None, Some(StockSource::Own), Some(StockSource::FromPrevious)] {
            let (world, mut h) = behind_an_empty_setup(second, own);
            let mut last = "Setup3";
            if let Some(source) = after {
                h.execute(&world, SetSetupProbeWorkOffset::new(&world, Some("Setup3"), false).expect("off"));
                next(&world, &mut h, "Setup3", "Setup4", Some(source));
                probe_in(&world, &mut h, "Setup4", 3);
                last = "Setup4";
            }
            let real = second[2].min(own[2]);
            // A wider block of Setup2 stands to its own top round the one of Setup3.
            let highest = if second[0] > own[0] { second[2] } else { real };
            // The heights of the operation start from the block of Setup3.
            let declared = own[2];
            let goes = if declared + OVER <= highest { highest + OVER } else { declared + OVER };
            let got = path_of(&world, &mut h);
            let sim = incoming(&world, last).map(|b| b.max[2]);
            rows += 1;
            raised += usize::from(goes > declared + OVER);
            if got != Ok((real, goes)) || !sim.as_ref().is_ok_and(|top| (top - highest).abs() < 1e-6) {
                bad.push(format!("Setup2 {second:?}, Setup3 {own:?}, Setup4 {after:?}: {got:?}, simulation {sim:?}"));
            }
        }
    }
    assert!(bad.is_empty(), "{} of {rows} rows\n{}", bad.len(), bad.join("\n"));
    assert_eq!((rows, raised), (48, 9), "the rows, and those that the stock beside the block raised");
}

/// A clearance that the user set in the stock. The path was raised out of it, and
/// the posted way was not.
#[test]
fn the_posted_way_is_over_a_low_clearance_of_the_user() {
    let (world, mut h) = two(Some(19.5), StockSource::FromPrevious);
    let mut params = model::operation_of(&world, &model::find_by_name(&world, "ProbeWCS1").expect("the probe")).expect("op").params;
    if let OpParams::Probe { clearance_z, .. } = &mut params {
        *clearance_z = Height::fixed(5.0);
    }
    h.execute(&world, camcraft_app::commands::EditOperationParams::new(&world, "ProbeWCS1", params).expect("a low clearance"));
    assert_eq!(path_of(&world, &mut h), Ok((19.5, 19.5 + OVER)));
    assert_eq!(posted_way(&world), ["G00 X0. Y0.", "G00 G43 H01 Z44.5"]);
}

// The clearance that the user set.
#[path = "probe_clearance_user.rs"]
mod user;
