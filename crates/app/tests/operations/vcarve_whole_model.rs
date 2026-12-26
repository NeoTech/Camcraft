//! #9097: a V-Carve of a whole model carves inside the section at Top. For
//! a block with an engraved letter that is the land round the letter, so
//! the operation is refused by name and nothing posts. The picked letter,
//! and a model of only the letters, still carve.
//!
//! Provenance: the issue's own block, built in code; no vendor material.
//!
//! Gate map (#9097): covers app::operation::material_source,
//! app::operation::vcarve_op, motion::machining2d::vcarve_source,
//! app::posting.

use camcraft_app::cl::MoveKind;
use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, SetStock};
use camcraft_app::geometry::feature;
use camcraft_app::geometry::{Mesh, Point3, Triangle};
use camcraft_app::operation::{self, FeatureSel, GeoSel, Height, OpParams, OpType, SrcRef, Tilt, seed_params};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::{model, posting};
use flecs_ecs::prelude::World;

const VBIT: &str = "CM-0600-90";
const XS: [f64; 6] = [0.0, 14.0, 18.0, 22.0, 26.0, 40.0];
const YS: [f64; 6] = [-10.0, -6.0, -2.0, 2.0, 6.0, 10.0];

/// The cells of the letter L, and of a square letter O.
const L: &[(usize, usize)] = &[(1, 1), (1, 2), (1, 3), (2, 1), (3, 1)];
const O: &[(usize, usize)] = &[(1, 1), (2, 1), (3, 1), (1, 2), (3, 2), (1, 3), (2, 3), (3, 3)];

/// The grid from Z-10: the letter's cells up to `letter`, the others up to
/// `land`. A height of -10 is no material.
fn grid(cells: &[(usize, usize)], letter: f64, land: f64) -> Vec<Triangle> {
    let h = |i: usize, j: usize| if cells.contains(&(i, j)) { letter } else { land };
    // The height of the neighbour; outside the grid there is no material.
    let at = |i: Option<usize>, j: Option<usize>| match (i, j) {
        (Some(i), Some(j)) if i < 5 && j < 5 => h(i, j),
        _ => -10.0,
    };
    let p = Point3::new;
    let mut f = Vec::new();
    let mut quad = |a, b, c, d| f.extend([Triangle::new(a, b, c), Triangle::new(a, c, d)]);
    for i in 0..5 {
        for j in 0..5 {
            let z = h(i, j);
            if z <= -10.0 {
                continue;
            }
            let (x0, x1, y0, y1) = (XS[i], XS[i + 1], YS[j], YS[j + 1]);
            quad(p(x0, y0, z), p(x1, y0, z), p(x1, y1, z), p(x0, y1, z));
            quad(p(x0, y0, -10.0), p(x0, y1, -10.0), p(x1, y1, -10.0), p(x1, y0, -10.0));
            for (n, a, b) in [
                (at(Some(i + 1), Some(j)), (x1, y0), (x1, y1)),
                (at(i.checked_sub(1), Some(j)), (x0, y1), (x0, y0)),
                (at(Some(i), Some(j + 1)), (x1, y1), (x0, y1)),
                (at(Some(i), j.checked_sub(1)), (x0, y0), (x1, y0)),
            ] {
                if n < z {
                    quad(p(a.0, a.1, n), p(b.0, b.1, n), p(b.0, b.1, z), p(a.0, a.1, z));
                }
            }
        }
    }
    f
}

/// The model turned so that its top is its -Y side.
fn on_the_side(f: Vec<Triangle>) -> Vec<Triangle> {
    let t = |p: Point3| Point3::new(p.x, -p.z, p.y);
    f.into_iter().map(|q| Triangle::new(t(q.a), t(q.b), t(q.c))).collect()
}

fn carve(flat: bool, tilted: bool) -> OpParams {
    let mut p = seed_params(OpType::VCarve.ordinal());
    if let OpParams::VCarve { clearance_z, top_z, bottom_z, flat_clear, tilt, .. } = &mut p {
        (*clearance_z, *top_z, *bottom_z) = (Height::fixed(40.0), Height::fixed(10.0), Height::fixed(9.8));
        *flat_clear = flat;
        *tilt = tilted.then_some(Tilt { basis_version: 1, a_deg: 90.0, b_deg: 0.0, origin: [0.0; 3] });
    }
    if let OpParams::VCarve { flat_stepover, .. } = &mut p {
        *flat_stepover = 0.1;
    }
    p
}

fn job(part: Vec<Triangle>) -> (World, History) {
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", Mesh::from_facets(part)));
    let at = Location { pos: Point3::new(20.0, 0.0, -10.0), ..Location::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 40.0, dy: 20.0, dz: 20.0 }, at).expect("stock"));
    let t = catalog().into_iter().find(|(n, _)| *n == VBIT).map(|(_, t)| t).expect("catalog");
    h.execute(&world, AddTool::new(&world, VBIT, t).expect("tool"));
    (world, h)
}

fn whole() -> SrcRef {
    SrcRef::Entity("part".into())
}

/// The edges of the letter in the top face, as picks.
fn letter_rim(world: &World) -> SrcRef {
    let e = model::find_by_name(world, "part").expect("part");
    let f = model::features_of(world, &e).expect("features");
    let on_rim = |p: &[f64; 3]| (p[2] - 10.0).abs() < 1e-6 && p[0] > 13.9 && p[0] < 26.1 && p[1].abs() < 6.1;
    let picks: Vec<GeoSel> = feature::chains(&f)
        .into_iter()
        .filter(|c| feature::chain_points(&f, c).iter().all(on_rim))
        .map(|c| GeoSel { entity: "part".into(), feature: FeatureSel::Chain(c.id) })
        .collect();
    assert!(!picks.is_empty(), "the letter has edges in the top face");
    SrcRef::Selection(picks)
}

/// The whole-model V-Carve of `part` is refused with `words`, it draws no
/// outline, and nothing posts.
fn refused(part: Vec<Triangle>, params: OpParams, words: &str, tag: &str) {
    let (world, h) = job(part);
    refused_in(&world, h, whole(), params, words, tag);
}

/// [`refused`] for `source` in a job that stands.
fn refused_in(world: &World, mut h: History, source: SrcRef, params: OpParams, words: &str, tag: &str) {
    h.execute(world, CreateOperation::new(world, "V", VBIT, source, params).expect("created; generate judges it"));
    let why = GenerateOperation::new(world, "V").err().map(|e| e.to_string()).expect("the operation is refused");
    assert!(why.contains(words) && why.contains("a model of only the letters"), "{tag}: {why}");
    let e = model::find_by_name(world, "V").expect("op");
    let op = model::operation_of(world, &e).expect("op");
    assert!(operation::region_of(world, &op).is_none(), "{tag}: the preview draws no outline");
    let out = std::env::temp_dir().join(format!("camcraft-9097-{tag}-{}.nc", std::process::id()));
    let _ = std::fs::remove_file(&out);
    assert!(posting::post_setup(world, &out).is_err(), "{tag}: nothing posts");
    assert!(!out.exists(), "{tag}: no file is written");
}

/// The V-Carve of `source` generates with nothing that holds the post, and
/// each cut under Top ends in one of `cells`.
fn carves_in(world: &World, h: &mut History, source: SrcRef, cells: &[(usize, usize)]) {
    h.execute(world, CreateOperation::new(world, "V", VBIT, source, carve(true, false)).expect("create"));
    h.execute(world, GenerateOperation::new(world, "V").expect("it carves"));
    let e = model::find_by_name(world, "V").expect("op");
    let tp = model::toolpath_of(world, &e).expect("a path");
    assert!(!tp.warnings.iter().any(|w| w.blocks_post()), "{:?}", tp.warnings);
    let cuts: Vec<Point3> = tp.path.moves.iter().filter(|m| m.kind != MoveKind::Rapid && m.to.z < 9.999).map(|m| m.to).collect();
    assert!(cuts.len() > 20, "the floor is cleared: {} cuts", cuts.len());
    let inside = |p: &Point3| {
        cells.iter().any(|&(i, j)| p.x >= XS[i] && p.x <= XS[i + 1] && p.y >= YS[j] && p.y <= YS[j + 1])
    };
    let astray = cuts.iter().find(|p| !inside(p));
    assert!(astray.is_none(), "a cut outside the letter: {astray:?}");
}

#[test]
fn an_engraved_letter_with_the_whole_block_as_the_source_is_refused() {
    let floor = "flat floor 0.200 mm under Top";
    refused(grid(L, 9.8, 10.0), carve(true, false), floor, "top");
    refused(grid(L, 9.8, 10.0), carve(false, false), floor, "no-flat-clearing");
    refused(grid(O, 9.8, 10.0), carve(true, false), floor, "island");
}

/// The stock as the source, where the stock is the engraved block itself.
#[test]
fn an_engraved_letter_in_the_stock_as_the_source_is_refused() {
    let (world, mut h) = job(grid(L, 9.8, 10.0));
    let shape = StockShape::FromModel { source: "part".into() };
    h.execute(&world, SetStock::new(&world, shape, Location::default()).expect("stock"));
    refused_in(&world, h, SrcRef::Stock, carve(true, false), "flat floor 0.200 mm under Top", "stock");
}

#[test]
fn an_engraved_letter_on_the_side_is_refused_on_the_tilted_plane() {
    refused(on_the_side(grid(L, 9.8, 10.0)), carve(true, true), "flat floor 0.200 mm under Top", "side");
}

#[test]
fn an_engraving_over_a_thin_floor_is_refused() {
    refused(grid(L, -9.7, 10.0), carve(true, false), "flat floor 19.700 mm under Top", "thin");
}

#[test]
fn the_picked_letter_of_the_same_block_carves_in_the_letter() {
    let (world, mut h) = job(grid(L, 9.8, 10.0));
    let rim = letter_rim(&world);
    carves_in(&world, &mut h, rim, L);
}

#[test]
fn a_model_of_only_the_letter_carves_in_the_letter() {
    for cells in [L, O] {
        let (world, mut h) = job(grid(cells, 10.0, -10.0));
        carves_in(&world, &mut h, whole(), cells);
    }
}
