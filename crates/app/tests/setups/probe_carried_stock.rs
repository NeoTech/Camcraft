//! #8618: the setup-managed "Probe work offset" on a setup that carries
//! stock from an earlier one. The target is the centre of the carried
//! stock box at the carried (dexel) top, not the declared stock top, and
//! the clearance rises to that Z plus 25. The carried refusals of
//! `operation/job.rs` (declared stock beyond the carried block, a carried
//! body that cannot be read, no solid top at the probe centre) name the
//! probe operation. A column that the earlier setups cut through is air for
//! the probe, also after a flip, where the grid keeps its old top (#8777).
//! Gate map: covers app::operation::setup_probe_aim, app::rest::standing and sim::stock_sim::touch_top.
//! Provenance: our own fixtures (docs/decisions/6645-setup-probe-work-offset.md).

use super::{
    add_tool, at, catalog_tool, create_face, model, new_world, CreateOperation, CreateSetup, GenerateOperation,
    History, SetStock, SrcRef, StockShape, World,
};
use camcraft_app::commands::{
    ActivateSetup, AddTool, AlignPartToSetup, CreatePatternFolder, EditOperationParams, ImportModel, RegenerateProgram,
    SetSetupProbeWorkOffset, SetSetupStockSource,
};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{cube, Mesh, Point3, Triangle};
use camcraft_app::links::Links;
use camcraft_app::machining3d::Entry3D;
use camcraft_app::operation::{Height, OpParams};
use camcraft_app::schema::{Location, PatternKind, PatternOrder};
use camcraft_app::setup_align::AlignPreset;
use camcraft_app::setup_stock::StockSource;

/// Part X 10..70, Y -10..50, Z 0..16 in a 60 x 60 box stock from Z -2
/// to 18 (centre X 40, Y 20). Setup1 faces the top to `cut1`. Setup2 is
/// made from Setup1's datum.
fn setup2_doc(cut1: f64) -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    let part = cube(Point3::new(10.0, -10.0, 0.0), Point3::new(70.0, 50.0, 16.0));
    h.execute(&world, ImportModel::from_mesh("part", part));
    let stock = SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, at(40.0, 20.0, -2.0));
    h.execute(&world, stock.expect("stock"));
    add_tool(&world, &mut h, "EM-0400-2FL");
    h.execute(&world, AddTool::new(&world, "PRB-0400", catalog_tool("PRB-0400")).expect("probe tool"));
    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
    create_face(&world, &mut h, "Face1", cut1);
    h.execute(&world, CreateSetup::new(&world, None, Some("Setup1")).expect("Setup2"));
    (world, h)
}

/// [`setup2_doc`] with Setup2 flipped about X: it carries Setup1's cut
/// stock upside down, so Setup1's untouched bottom (-2) stands on top at Z 18.
fn carried_doc(cut1: f64) -> (World, History) {
    let (world, mut h) = setup2_doc(cut1);
    h.execute(&world, AlignPartToSetup::preset(&world, "Setup2", AlignPreset::FlipX).expect("flip"));
    (world, h)
}

/// Setup2 (active) declares its own box stock, `dx` x `dy` x `dz`,
/// centred on the part in X/Y, from Z `z0`.
fn declare_setup2_stock(world: &World, h: &mut History, dx: f64, dy: f64, dz: f64, z0: f64) {
    h.execute(world, ActivateSetup::new(world, Some("Setup2")).expect("activate Setup2"));
    let stock = SetStock::new(world, StockShape::Box { dx, dy, dz }, at(40.0, 20.0, z0));
    h.execute(world, stock.expect("Setup2 stock"));
}

fn enable_setup2_probe(world: &World, h: &mut History) {
    h.execute(world, SetSetupProbeWorkOffset::new(world, Some("Setup2"), true).expect("enable on Setup2"));
}

fn generate_err(world: &World, name: &str) -> String {
    match GenerateOperation::new(world, name) {
        Ok(_) => panic!("{name}: generation must refuse"),
        Err(e) => e.to_string(),
    }
}

/// The generated probe path's (X, Y) of its first move, its highest Z
/// (the clearance) and its lowest Z (the expected contact, the target).
fn probe_path(world: &World, name: &str) -> (f64, f64, f64, f64) {
    let cmd = GenerateOperation::new(world, name).unwrap_or_else(|e| panic!("{name}: {e}"));
    let mut h = History::default();
    h.execute(world, cmd);
    let e = model::find_by_name(world, name).expect("probe op");
    let tp = model::toolpath_of(world, &e).expect("generated probe path");
    let first = tp.path.moves.first().expect("a move").from;
    let zs = tp.path.moves.iter().flat_map(|m| [m.from.z, m.to.z]);
    let (lo, hi) = zs.fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), z| (lo.min(z), hi.max(z)));
    for m in &tp.path.moves {
        assert!((m.from.x, m.from.y) == (first.x, first.y) && (m.to.x, m.to.y) == (first.x, first.y), "{m:?}");
    }
    (first.x, first.y, hi, lo)
}

#[test]
fn carried_setup_probe_targets_the_carried_top_not_the_declared_stock() {
    // Setup2 declares a 10 mm box (top Z 10) inside the carried block's
    // X/Y: the declared top is not what Setup2 meets - the carried top is
    // Setup1's uncut bottom, flipped up to Z 18.
    let (world, mut h) = carried_doc(16.0);
    declare_setup2_stock(&world, &mut h, 60.0, 60.0, 10.0, 0.0);
    enable_setup2_probe(&world, &mut h);
    let (x, y, clearance, target_z) = probe_path(&world, "ProbeWCS1");
    assert_eq!((x, y), (40.0, 20.0), "X/Y at the carried box centre");
    assert_eq!(target_z, 18.0, "Z at the carried top, not the declared top 10");
    assert_eq!(clearance, 18.0 + 25.0, "clearance at the carried top plus 25");

    // A clearance set below the carried top is raised to that top plus 25.
    let e = model::find_by_name(&world, "ProbeWCS1").expect("probe op");
    let mut low = model::operation_of(&world, &e).expect("operation").params;
    if let OpParams::Probe { clearance_z, .. } = &mut low {
        *clearance_z = Height::fixed(5.0);
    }
    h.execute(&world, EditOperationParams::new(&world, "ProbeWCS1", low).expect("lower clearance"));
    let (_, _, clearance, target_z) = probe_path(&world, "ProbeWCS1");
    assert_eq!((clearance, target_z), (18.0 + 25.0, 18.0), "clearance raised to the carried top plus 25");
}

#[test]
fn carried_setup_probe_targets_the_top_that_setup1_cut() {
    // #8779 review: unflipped, Setup2 takes the stock Setup1 leaves - its
    // top is the face Setup1 cut at Z 16, not the uncut block top 18.
    let (world, mut h) = setup2_doc(16.0);
    h.execute(&world, SetSetupStockSource::new(&world, "Setup2", StockSource::FromPrevious).expect("carry"));
    enable_setup2_probe(&world, &mut h);
    let (x, y, _, target_z) = probe_path(&world, "ProbeWCS1");
    assert_eq!((x, y, target_z), (40.0, 20.0, 16.0), "the top that Setup1 cut");
}

#[test]
fn carried_setup_probe_refuses_declared_stock_beyond_the_carried_block() {
    let (world, mut h) = carried_doc(16.0);
    declare_setup2_stock(&world, &mut h, 70.0, 70.0, 20.0, -2.0);
    enable_setup2_probe(&world, &mut h);
    let err = generate_err(&world, "ProbeWCS1");
    assert!(
        err.contains("ProbeWCS1: setup-managed 'Probe work offset' cannot use declared stock beyond carried stock from 'Setup1'"),
        "{err}"
    );
}

#[test]
fn carried_setup_probe_refuses_a_carried_stock_it_cannot_read() {
    // Enabled on the solid carried block, then Setup1's stock becomes a
    // bare vertical wall (no area seen from above): Setup2 still carries
    // from Setup1, and reading the carried body refuses - named by the
    // probe operation.
    let (world, mut h) = carried_doc(16.0);
    enable_setup2_probe(&world, &mut h);
    let a = |x: f64, z: f64| Point3::new(x, 20.0, z);
    let wall = Mesh::from_facets(vec![
        Triangle::new(a(10.0, -2.0), a(70.0, -2.0), a(70.0, 18.0)),
        Triangle::new(a(10.0, -2.0), a(70.0, 18.0), a(10.0, 18.0)),
    ]);
    h.execute(&world, ImportModel::from_mesh("wall", wall));
    h.execute(&world, ActivateSetup::new(&world, Some("Setup1")).expect("activate Setup1"));
    let stock = SetStock::new(&world, StockShape::FromModel { source: "wall".into() }, Location::default());
    h.execute(&world, stock.expect("wall Setup1 stock"));
    let err = generate_err(&world, "ProbeWCS1");
    assert!(err.contains("ProbeWCS1: invalid stock simulation setup: stock mesh is empty or flat in XY"), "{err}");
}

fn concat(boxes: Vec<Mesh>) -> Mesh {
    let tris: Vec<Triangle> = boxes.iter().flat_map(|m| m.facets.iter().copied()).collect();
    Mesh::from_facets(tris)
}

/// The 60 x 60 x 20 stock block of `carried_doc` with a 20 x 20 mm
/// through-hole at its centre (X 40, Y 20).
fn holed_stock() -> Mesh {
    let b = |x0: f64, y0: f64, x1: f64, y1: f64| cube(Point3::new(x0, y0, -2.0), Point3::new(x1, y1, 18.0));
    concat(vec![b(10.0, -10.0, 30.0, 50.0), b(50.0, -10.0, 70.0, 50.0), b(30.0, -10.0, 50.0, 10.0), b(30.0, 30.0, 50.0, 50.0)])
}

#[test]
fn carried_setup_probe_refuses_a_hole_at_the_carried_centre() {
    // Enabled on the solid carried block, then Setup1's stock becomes a
    // block with a through-hole at the centre: the carried stock has no
    // top under the probe, and generation refuses by name.
    let (world, mut h) = carried_doc(16.0);
    enable_setup2_probe(&world, &mut h);
    h.execute(&world, ImportModel::from_mesh("holed", holed_stock()));
    h.execute(&world, ActivateSetup::new(&world, Some("Setup1")).expect("activate Setup1"));
    let stock = SetStock::new(&world, StockShape::FromModel { source: "holed".into() }, Location::default());
    h.execute(&world, stock.expect("holed Setup1 stock"));
    let err = generate_err(&world, "ProbeWCS1");
    assert!(err.contains(NO_TOP), "{err}");
}

const NO_TOP: &str = "ProbeWCS1: incoming carried stock has no solid top surface at probe center (40.00, 20.00)";
const NOTHING_CARRIED: &str = "ProbeWCS1: setup-managed 'Probe work offset' has no verified incoming carried stock";

/// A round hole that Setup1 cuts at the stock centre, down to `bottom_z`.
fn centre_hole(world: &World, h: &mut History, bottom_z: f64) {
    round_cut(world, h, 8.0, bottom_z);
}

/// The round pocket that takes the whole block away: its corners are 42.4 mm out.
fn clear_the_block(world: &World, h: &mut History) {
    round_cut(world, h, 44.0, -3.0);
}

fn round_cut(world: &World, h: &mut History, radius: f64, bottom_z: f64) {
    h.execute(world, ActivateSetup::new(world, Some("Setup1")).expect("activate Setup1"));
    let hole = OpParams::Circular {
        pass_start: Default::default(), links: Links::PLANAR, center: Point2::new(40.0, 20.0), radius, vault: false, stepover: 2.0,
        stock_to_leave: 0.0, clearance_z: Height::fixed(43.0), retract_z: Some(Height::fixed(23.0)), top_z: Height::fixed(18.0),
        bottom_z: Height::fixed(bottom_z), stepdown: 4.0, feed: 1200.0, plunge_feed: 300.0, climb: true, entry: Entry3D::Helix,
        helix_radius: 1.0, tilt: None, picks: Default::default(),
    };
    h.execute(world, CreateOperation::new(world, "Hole1", "EM-0400-2FL", SrcRef::Stock, hole).expect("hole"));
    h.execute(world, GenerateOperation::new(world, "Hole1").expect("generate hole"));
    h.execute(world, ActivateSetup::new(world, Some("Setup2")).expect("activate Setup2"));
}

/// Face1 in a pattern folder: the probe then reads the stock with each copy cut.
fn face_in_a_folder(world: &World, h: &mut History) {
    let kind = PatternKind::Linear { dir: [1.0, 0.0, 0.0], count: 2, spacing: 1.0 };
    h.execute(world, CreatePatternFolder::new(world, &kind, PatternOrder::ByTool, &["Face1".to_owned()]).expect("folder"));
    h.execute(world, RegenerateProgram::new(world));
}

/// The simulation carries nothing into Setup2, so no top is there to state a
/// height from, and the probe says that.
#[track_caller]
fn refused_as_nothing_carried(world: &World, h: &mut History) {
    let body = camcraft_app::stock_sim::incoming_body(world, "Setup2").expect("the simulation reads it");
    assert!(body.holding_bounds().is_none(), "nothing but a film is carried");
    enable_setup2_probe(world, h);
    let err = generate_err(world, "ProbeWCS1");
    assert!(err.contains(NOTHING_CARRIED), "{err}");
}

#[test]
fn carried_setup_probe_refuses_when_setup1_cut_the_block_away() {
    let (world, mut h) = carried_doc(16.0);
    clear_the_block(&world, &mut h);
    refused_as_nothing_carried(&world, &mut h);
}

#[test]
fn carried_setup_probe_refuses_when_setup1_faced_the_block_away() {
    // The block ends at Z -2.
    for (folder, cut) in [(false, -2.0), (false, -1.99), (true, -2.0)] {
        let (world, mut h) = carried_doc(cut);
        if folder {
            face_in_a_folder(&world, &mut h);
        }
        refused_as_nothing_carried(&world, &mut h);
    }
}

#[test]
fn carried_setup_probe_refuses_when_an_unflipped_setup_left_no_stock() {
    let (world, mut h) = setup2_doc(16.0);
    h.execute(&world, SetSetupStockSource::new(&world, "Setup2", StockSource::FromPrevious).expect("carry"));
    clear_the_block(&world, &mut h);
    refused_as_nothing_carried(&world, &mut h);
}

#[test]
fn carried_setup_probe_still_touches_the_thin_stock_that_stands() {
    // Half a millimetre is left: Setup1's untouched bottom is the top at Z 18.
    for folder in [false, true] {
        let (world, mut h) = carried_doc(-1.5);
        if folder {
            face_in_a_folder(&world, &mut h);
        }
        enable_setup2_probe(&world, &mut h);
        assert_eq!(probe_path(&world, "ProbeWCS1"), (40.0, 20.0, 43.0, 18.0), "folder {folder}");
    }
}

#[test]
fn carried_setup_probe_refuses_over_a_hole_that_setup1_cut_through() {
    // The stock round the hole stands, and the probe goes to its centre.
    for folder in [false, true] {
        let (world, mut h) = carried_doc(16.0);
        centre_hole(&world, &mut h, -3.0);
        if folder {
            face_in_a_folder(&world, &mut h);
        }
        enable_setup2_probe(&world, &mut h);
        let err = generate_err(&world, "ProbeWCS1");
        assert!(err.contains(NO_TOP), "folder {folder}: {err}");
    }
}

#[test]
fn carried_setup_probe_touches_the_bottom_of_a_blind_hole() {
    // The bottom that the hole leaves is the top after the flip.
    let (world, mut h) = carried_doc(16.0);
    centre_hole(&world, &mut h, 2.0);
    enable_setup2_probe(&world, &mut h);
    assert_eq!(probe_path(&world, "ProbeWCS1"), (40.0, 20.0, 43.0, 18.0));
}

/// Setup3 has its own block in the hold of the flipped Setup2, and Setup1 cut
/// the hole at the centre down to `bottom_z`.
fn behind_a_clip(bottom_z: f64) -> World {
    let (world, mut h) = carried_doc(16.0);
    centre_hole(&world, &mut h, bottom_z);
    h.execute(&world, CreateSetup::new(&world, None, Some("Setup2")).expect("Setup3"));
    h.execute(&world, ActivateSetup::new(&world, Some("Setup3")).expect("activate Setup3"));
    let stock = SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, at(40.0, 20.0, -2.0));
    h.execute(&world, stock.expect("Setup3 stock"));
    // Unpicked, the source of Setup3 follows the stock: the choice is stored by a change.
    for source in [StockSource::FromPrevious, StockSource::Own] {
        h.execute(&world, SetSetupStockSource::new(&world, "Setup3", source).expect("the stock source"));
    }
    h.execute(&world, SetSetupProbeWorkOffset::new(&world, Some("Setup3"), true).expect("enable on Setup3"));
    assert!(camcraft_app::rest::clipped_digest(&world, "ProbeWCS1", Some("Setup3")).is_some(), "a cut stands behind the clip");
    world
}

#[test]
fn a_setup_probe_behind_a_clip_refuses_over_a_hole_that_setup1_cut_through() {
    let err = generate_err(&behind_a_clip(-3.0), "ProbeWCS1");
    assert!(err.contains("ProbeWCS1: no stock stands at the probe center (40.00, 20.00)"), "{err}");
}

#[test]
fn a_setup_probe_behind_a_clip_touches_the_bottom_of_a_blind_hole() {
    let (x, y, _, z) = probe_path(&behind_a_clip(2.0), "ProbeWCS1");
    assert_eq!((x, y, z), (40.0, 20.0, 18.0));
}

