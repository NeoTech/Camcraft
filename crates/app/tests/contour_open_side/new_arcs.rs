//! #8738: beside a "Do not touch" item the new arcs of a DXF sketch contour go into
//! the path after its plan. The laws read on the plan must hold with the arcs too: the
//! wall of a sided open chain, and the count of the cuts that the tab lift reads.
//!
//! Provenance: our own fixtures over our own commands; DXF geometry uses public
//! Autodesk ASCII DXF group codes.

use std::fmt::Write as _;
use std::path::Path;

use camcraft_app::cl::{Move, MoveKind, Toolpath};
use camcraft_app::commands::{
    AddTool, CreateOperation, DxfOptions, EditOperationParams, GenerateOperation, History,
    ImportDxf, ImportModel, SetStock,
};
use camcraft_app::geo2d::Point2;
use camcraft_app::links::Link;
use camcraft_app::machining2d::{Lead, Side};
use camcraft_app::operation::{
    self, AreaControls, ChainOverride, ChainSide, DoNotTouch, FeatureSel, GeoSel, Height,
    HeightReference, OpParams, OpType, SrcRef,
};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;
use camcraft_app::{model, posting, sketch};
use camcraft_motion::machining2d::{SidedWall, sided_chain_path_clear};

const TOOL: &str = "EM-0600-4FL";
/// The top of the 10 mm sheet.
const TOP: f64 = 10.0;

#[derive(Clone, Copy)]
struct Job {
    side: Side,
    /// The open chains are a second drawing.
    split: bool,
    /// Where each open line stands, and its side.
    open: &'static [(f64, Option<ChainSide>)],
    /// The item goes to this X.
    item_x: f64,
    tabs: u32,
}

/// A 64-facet outline of R20 about (100, 100), a facet square to +X.
fn outline() -> Vec<[f64; 2]> {
    let half = std::f64::consts::PI / 64.0;
    (0..64).map(|k| f64::from(2 * k + 1) * half).map(|a| [100.0 + 20.0 * a.cos(), 100.0 + 20.0 * a.sin()]).collect()
}

fn polyline(out: &mut String, layer: &str, pts: &[[f64; 2]], closed: bool) {
    let _ = write!(out, "0\nLWPOLYLINE\n8\n{layer}\n90\n{}\n70\n{}\n", pts.len(), i32::from(closed));
    for [x, y] in pts {
        let _ = write!(out, "10\n{x:.9}\n20\n{y:.9}\n");
    }
}

/// A box from (40, 50, -5) to (`x`, 150, `top`).
fn write_box(path: &Path, x: f64, top: f64) {
    let v = |i: usize| [[40.0, x][i & 1], [50.0, 150.0][i >> 1 & 1], [-5.0, top][i >> 2]];
    let mut s = String::from("solid b\n");
    for [a, b, c, d] in [[4, 5, 7, 6], [0, 2, 3, 1], [0, 1, 5, 4], [2, 6, 7, 3], [1, 3, 7, 5], [2, 0, 4, 6]] {
        for t in [[a, b, c], [a, c, d]] {
            s.push_str("facet normal 0 0 0\nouter loop\n");
            for [x, y, z] in t.map(v) {
                let _ = writeln!(s, "vertex {x} {y} {z}");
            }
            s.push_str("endloop\nendfacet\n");
        }
    }
    std::fs::write(path, s + "endsolid b\n").expect("stl");
}

/// The path of the job. It must post.
fn cut(tag: &str, job: Job) -> Toolpath {
    let dir = std::env::temp_dir().join(format!("camcraft-8738-open-{}-{tag}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let world = new_world();
    let mut h = History::default();
    let sheet = StockShape::Box { dx: 300.0, dy: 240.0, dz: TOP };
    h.execute(&world, SetStock::new(&world, sheet, Location::default()).expect("stock"));
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog tool");
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
    let stl = dir.join("item.stl");
    write_box(&stl, job.item_x, TOP - 2.0);
    h.execute(&world, ImportModel::new(&stl).expect("the item").renamed("item"));

    let mut drawings = vec![("draw", String::new())];
    polyline(&mut drawings[0].1, "c", &outline(), true);
    if job.split {
        drawings.push(("wall", String::new()));
    }
    let walls = drawings.len() - 1;
    for (i, &(x, _)) in job.open.iter().enumerate() {
        polyline(&mut drawings[walls].1, &format!("o{i}"), &[[x, 130.0], [x, 70.0]], false);
    }
    for (name, entities) in &drawings {
        let file = dir.join(format!("{name}.dxf"));
        let text = format!("0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n{entities}0\nENDSEC\n0\nEOF\n");
        std::fs::write(&file, text).expect("dxf");
        h.execute(&world, ImportDxf::new(&world, None, &file, &DxfOptions::default()).expect("import"));
    }
    let pick = |drawing: &str, layer: &str| {
        let (_, sk) = sketch::find(&world, drawing).expect("the sketch");
        let id = sk.data.chains().by_layer(layer)[0].id();
        (GeoSel { entity: drawing.into(), feature: FeatureSel::SketchChain(id) }, id)
    };
    let mut src = vec![pick("draw", "c").0];
    let mut overrides = Vec::new();
    for (i, &(_, side)) in job.open.iter().enumerate() {
        let name = drawings[walls].0;
        let (sel, chain) = pick(name, &format!("o{i}"));
        src.push(sel);
        if side.is_some() {
            overrides.push(ChainOverride { entity: name.into(), chain, side, reverse: false });
        }
    }
    let mut params = operation::seed_params(OpType::Contour.ordinal());
    if let OpParams::Contour { side, clearance_z, retract_z, top_z, bottom_z, stepdown, lead, tolerance, tab_count, tab_height, chain_overrides, links, .. } = &mut params {
        *clearance_z = Height::of(HeightReference::TopOfStock, 10.0);
        *retract_z = Height::of(HeightReference::TopOfStock, if job.tabs > 0 { 0.5 } else { 5.0 });
        *top_z = Height::of(HeightReference::TopOfStock, 0.0);
        *bottom_z = Height::of(HeightReference::TopOfStock, -2.0);
        (*stepdown, *lead, *tolerance) = (if job.tabs > 0 { 1.0 } else { 2.0 }, Lead::None, 0.05);
        (*side, *tab_count, *tab_height, *chain_overrides) = (job.side, job.tabs, 1.8, overrides);
        if job.tabs > 0 {
            links.level = Link::Retract;
        }
    }
    let item = model::find_by_name(&world, "item").expect("the item");
    let faces = model::features_of(&world, &item).expect("faces");
    let picks = faces.faces.iter().map(|f| GeoSel { entity: "item".into(), feature: FeatureSel::Face(f.id) }).collect();
    let area = AreaControls { do_not_touch: DoNotTouch { clearance: 0.5, picks }, ..AreaControls::default() };
    h.execute(&world, CreateOperation::new(&world, "C1", TOOL, SrcRef::Selection(src), params.clone()).expect("create"));
    h.execute(&world, EditOperationParams::with_area(&world, "C1", params, area).expect("item"));
    h.execute(&world, GenerateOperation::new(&world, "C1").expect("generate"));
    let op = model::find_by_name(&world, "C1").expect("op");
    let path = model::toolpath_of(&world, &op).expect("a toolpath").path;
    let posted = posting::post_setup_unwritten(&world);
    assert!(posted.is_ok(), "{tag}: the program posts: {:?}", posted.err());
    let _ = std::fs::remove_dir_all(&dir);
    path
}

fn arcs(path: &Toolpath) -> usize {
    path.moves.iter().filter(|m| m.arc.is_some()).count()
}

/// A wall on the left of the open line, so near that the lines of the cut clear it
/// and an arc on them does not: the facet at +X stands 2.995 mm from it.
const NEAR: &[(f64, Option<ChainSide>)] = &[(125.970909, Some(ChainSide::Left))];

fn clears_the_open_wall(side: Side, split: bool, tag: &str) {
    let x = NEAR[0].0;
    let wall = SidedWall { label: "wall".into(), pts: vec![Point2::new(x, 130.0), Point2::new(x, 70.0)], error: 1e-7 };
    let job = Job { side, split, open: NEAR, item_x: 110.0, tabs: 0 };
    let path = cut(tag, job);
    if let Err(e) = sided_chain_path_clear(&path, std::slice::from_ref(&wall), 3.0, TOP) {
        panic!("{tag}: {e}");
    }
    // Control: far from a wall the same cut has its new arcs.
    let far = cut(&format!("{tag}-far"), Job { open: &[(160.0, Some(ChainSide::Left))], ..job });
    assert!(arcs(&far) > arcs(&path), "{tag}: {} arcs far from the wall, {} near it", arcs(&far), arcs(&path));
}

#[test]
fn the_new_arcs_of_a_chain_stay_clear_of_a_sided_open_wall() {
    clears_the_open_wall(Side::Outside, false, "each");
}

#[test]
fn the_new_arcs_of_a_grouped_region_stay_clear_of_a_sided_open_wall() {
    clears_the_open_wall(Side::Auto, true, "group");
}

fn across(m: &Move) -> bool {
    m.kind == MoveKind::Rapid && (m.from.x - m.to.x).hypot(m.from.y - m.to.y) > 1e-6
}

/// The new arcs make the cuts of the closed loop fewer. The tab lift counts the cuts
/// of the closed loops: with the count of the lines it took the first cuts of the open
/// runs for tabbed ones, and lifted their rapids.
#[test]
fn the_tab_lift_counts_the_cuts_with_the_new_arcs() {
    const RUNS: &[(f64, Option<ChainSide>)] = &[(160.0, None), (168.0, None), (176.0, None)];
    let path = cut("tabs", Job { side: Side::Auto, split: true, open: RUNS, item_x: 112.0, tabs: 2 });
    assert!(arcs(&path) > 0, "control: the closed loop has arcs");
    let low = |m: &&Move| across(m) && m.from.z < TOP + 5.0;
    let runs: Vec<&Move> = path.moves.iter().filter(low).filter(|m| m.from.x > 150.0 && m.to.x > 150.0).collect();
    assert!(!runs.is_empty(), "control: the open runs have low rapids across");
    assert!(runs.iter().all(|m| (m.from.z - (TOP + 0.5)).abs() < 1e-9), "a rapid of an open run rose: {runs:?}");
}
