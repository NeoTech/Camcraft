//! The read of the columns: in 64 blocks at most, with the result of one column after
//! the other.
//! Provenance: our own fixtures.

use super::*;
use crate::commands::{
    ActivateSetup, AddTool, AlignPartToSetup, CreateOperation, CreateSetup, GenerateOperation, History, ImportModel, SetStock,
};
use crate::geometry::{Triangle, cube};
use crate::held_stock::{Held, rough};
use crate::operation::{Height, OpParams, SrcRef};
use crate::schema::Location;
use crate::setup_align::AlignPreset;
use crate::stock::StockShape;
use crate::world::new_world;

/// A bar DIA 140 x 20 with a Face in Setup1, turned over in Setup2.
fn faced() -> (World, Held) {
    faced_of(StockShape::Cylinder { diameter: 140.0, height: 20.0 })
}

fn faced_of(shape: StockShape) -> (World, Held) {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-50.0, -40.0, 0.0), Point3::new(50.0, 40.0, 16.0))));
    let at = Location { pos: Point3::new(0.0, 0.0, -2.0), ..Default::default() };
    h.execute(&world, SetStock::new(&world, shape, at).expect("stock"));
    let (name, tool) = crate::tools::catalog().into_iter().find(|(n, _)| *n == "EM-0400-2FL").expect("tool");
    h.execute(&world, AddTool::new(&world, name, tool).expect("tool"));
    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
    h.execute(&world, CreateSetup::new(&world, None, Some("Setup1")).expect("Setup2"));
    h.execute(&world, AlignPartToSetup::preset(&world, "Setup2", AlignPreset::FlipX).expect("flip"));
    h.execute(&world, ActivateSetup::new(&world, Some("Setup1")).expect("activate"));
    let face = OpParams::Face {
        floor_stock: 0.0,
        holes: Default::default(),
        tilt: None,
        blend_turns: false,
        blend_radius: None,
        stepover: 3.0,
        clearance_z: Height::fixed(30.0),
        cut_z: Height::fixed(17.0),
        top_z: None,
        stepdown: None,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        picks: Default::default(),
    };
    h.execute(&world, CreateOperation::new(&world, "Face1", name, SrcRef::Stock, face).expect("face"));
    h.execute(&world, GenerateOperation::new(&world, "Face1").expect("path"));
    let held = rough(&world, Some("Setup2")).expect("known").expect("taken over");
    (world, held)
}

fn bits(columns: &[Spans]) -> Vec<Vec<[u64; 2]>> {
    columns.iter().map(|c| c.iter().map(|s| [s.0.to_bits(), s.1.to_bits()]).collect()).collect()
}

#[test]
fn the_blocks_give_the_columns_of_one_after_the_other() {
    let (_world, held) = faced();
    let body = held.body();
    let n = body.dex.nx * body.dex.ny;
    assert!(n > 100 * BLOCKS, "{n} columns");
    let one_by_one: Vec<Spans> = (0..n).map(|k| material(body, k)).collect();
    assert_eq!(bits(&read_columns(body)), bits(&one_by_one));
}

/// The bound on the stack of a worker. Without it a pool of 80 makes 128 blocks or more
/// from a large grid. An overflow itself is no test: it does not come in each run.
#[test]
fn a_grid_of_each_size_goes_into_64_blocks_at_most() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let pool = rayon::ThreadPoolBuilder::new().num_threads(80).build().expect("pool");
    for n in [0, 1, 63, 64, 65, 1000, 172_800, 3_000_000] {
        let blocks = AtomicUsize::new(0);
        // The first closure runs one time for each block.
        let start = || blocks.fetch_add(1, Ordering::Relaxed);
        let sum: usize = pool.install(|| in_blocks(n).map_init(start, |_, k| k).sum());
        assert_eq!(sum, n * n.saturating_sub(1) / 2, "{n}: each number one time");
        let blocks = blocks.into_inner();
        assert!(blocks <= 64, "{n} columns in {blocks} blocks");
    }
}

/// A point is read on a stock with its exact history only. The field engine knows a face to
/// a cell, and that is no answer for a point.
#[test]
fn a_point_is_read_on_an_exact_stock_only() {
    use crate::stock_sim::{Backend, FIELD_BAND, with_carry_engine};
    let block = || faced_of(StockShape::Box { dx: 140.0, dy: 120.0, dz: 20.0 });
    let (_world, held) = block();
    let at = |h: &Held, p| h.near(&Plan::WORLD, (ALL, ALL)).underside(p);
    let low = held.whole().expect("box").min.z;
    assert!(held.exact() && at(&held, (0.3, 0.7)).is_some_and(|z| (z - low).abs() <= TOL), "{:?} {low}", at(&held, (0.3, 0.7)));
    assert_eq!(at(&held, (90.0, 0.0)), None, "beside the block");
    let (_world, field) = with_carry_engine(Backend::Field { band: FIELD_BAND }, block);
    assert!(!field.exact() && at(&field, (0.3, 0.7)).is_none());
}

/// A point on a line of a frame reads the same on the facets near the line as on the whole
/// surface, to the last bit, also where the frame is turned.
#[test]
fn a_point_near_a_line_reads_as_on_the_whole_surface() {
    let corner = |x: i32, y: i32| Point3::new(f64::from(x) * 3.0, f64::from(y) * 3.0, f64::from((x * 7 + y * 13).rem_euclid(5)));
    let mut all = Vec::new();
    for (x, y) in (-12..12).flat_map(|x| (-12..12).map(move |y| (x, y))) {
        let [a, b, c, d] = [corner(x, y), corner(x + 1, y), corner(x + 1, y + 1), corner(x, y + 1)];
        all.extend([Triangle::new(a, b, c), Triangle::new(a, c, d)]);
    }
    let count = all.len();
    let whole = Uncut::Mesh(all);
    for to in [(1.0, 0.0), (0.0, 1.0), (0.8, 0.6), (-0.6, 0.8)] {
        let plan = Plan::through((2.0, -3.0), (2.0 + to.0, -3.0 + to.1)).expect("a frame");
        for across in [-9.0, 0.0, 7.3] {
            let near = uncut_faces::near(&whole, &plan, ((-20.0, 20.0), (across, across)));
            assert!(matches!(&near, Uncut::Mesh(some) if some.len() * 4 < count), "it leaves most facets out");
            for k in 0..=80 {
                let at = plan.world(-20.0 + 0.5 * f64::from(k), across);
                let read = |w: &Uncut| uncut_faces::at_point(w, at).map(|z| (z.0.to_bits(), z.1.to_bits()));
                assert!(read(&whole).is_some(), "{to:?} {across} {k}");
                assert_eq!(read(&near), read(&whole), "{to:?} {across} {k}");
            }
        }
    }
}

/// Two facets at Z`z` with the corners `c`, one after the other round the face.
fn flat(c: [(f64, f64); 4], z: f64) -> [Triangle; 2] {
    let [a, b, c, d] = c.map(|(x, y)| Point3::new(x, y, z));
    [Triangle::new(a, b, c), Triangle::new(a, c, d)]
}

/// The box of a point has its sides along the world, so in a turned frame its corner is
/// further off the line than its side: the face that only the corner meets is kept too.
#[test]
fn the_facets_near_a_line_reach_the_corner_of_the_box_of_a_point() {
    let plan = Plan::through((0.0, 0.0), (1.0, 1.0)).expect("a frame");
    let band = |from: f64, to: f64| [(-20.0, from), (20.0, from), (20.0, to), (-20.0, to)].map(|(a, c)| plan.world(a, c));
    let step = 1.2 * TOL;
    let whole = Uncut::Mesh([flat(band(-5.0, step), 5.0), flat(band(step, 5.0), 1.0)].concat());
    let near = uncut_faces::near(&whole, &plan, ((-20.0, 20.0), (0.0, 0.0)));
    for at in [(0.0, 0.0), (3.7, 3.7), (-9.1, -9.1)] {
        let low = |w: &Uncut| uncut_faces::at_point(w, at).expect("material").0;
        assert!((low(&whole) - 1.0).abs() < 1e-9, "the corner meets the low face");
        assert_eq!(low(&near).to_bits(), low(&whole).to_bits(), "{at:?}");
    }
}

/// A point on a large face, also on the seam of its two facets, reads as the face. Past its
/// edge by more than the box of the point there is nothing.
#[test]
fn a_point_on_a_face_of_two_facets_is_always_read() {
    let (lo, hi) = ((-35.13, -35.71), (36.37, 35.9));
    let face = Uncut::Mesh(flat([lo, (hi.0, lo.1), hi, (lo.0, hi.1)], 1.0).to_vec());
    let on = |s: f64, t: f64| (lo.0 + s * (hi.0 - lo.0), lo.1 + t * (hi.1 - lo.1));
    for k in 1..200 {
        let s = f64::from(k) / 200.0;
        for at in [on(s, s), on(s, 0.31), on(0.77, s)] {
            let z = uncut_faces::at_point(&face, at);
            assert!(z.is_some_and(|z| (z.0 - 1.0).abs() < 1e-9 && (z.1 - 1.0).abs() < 1e-9), "{at:?} {z:?}");
        }
        for at in [(lo.0 - 1.5 * TOL, on(s, s).1), (hi.0 + 1.5 * TOL, on(s, s).1), (on(s, s).0, lo.1 - 1.5 * TOL), (on(s, s).0, hi.1 + 1.5 * TOL)] {
            assert_eq!(uncut_faces::at_point(&face, at), None, "{at:?} is past the edge");
        }
    }
}
