//! Pins of [`super::uncovered_tops`] (#9199): our own synthetic blocks.

use super::*;
use crate::geometry::cube;
use crate::stock_sim::{DeclaredGaps, Dexel};

fn slab(x0: f64, x1: f64, z0: f64, z1: f64) -> Vec<Triangle> {
    cube(Point3::new(x0, -10.0, z0), Point3::new(x1, 10.0, z1)).facets.to_vec()
}

/// A channel that lies on its side: open to X10, with a leg over it, a leg under
/// it, and a wall at X-10 to X-5.
fn lying_channel() -> Vec<Triangle> {
    [slab(-10.0, -5.0, 0.0, 30.0), slab(-5.0, 10.0, 20.0, 30.0), slab(-5.0, 10.0, 0.0, 10.0)].concat()
}

fn at(declared: &[Triangle], carried: &[Triangle], x: f64) -> Option<f64> {
    uncovered_tops(declared, carried, &[x], &[0.3]).map(|t| t[0])
}

#[test]
fn material_between_two_layers_is_read() {
    let full = slab(-10.0, 10.0, 0.0, 30.0);
    let legs = lying_channel();
    assert_eq!(at(&full, &legs, 3.0), Some(20.0), "the hollow, up to the leg over it");
    assert_eq!(at(&full, &legs, -7.0), Some(f64::NEG_INFINITY), "the wall is one layer");
    assert_eq!(at(&legs, &legs, 3.0), Some(f64::NEG_INFINITY), "the same model");
    assert_eq!(at(&slab(-10.0, 10.0, 0.0, 9.0), &legs, 3.0), Some(f64::NEG_INFINITY), "inside the lower leg");
    assert_eq!(at(&slab(-10.0, 10.0, 12.0, 14.0), &legs, 3.0), Some(14.0), "inside the hollow");
    assert_eq!(at(&slab(-10.0, 10.0, -5.0, 9.0), &legs, 3.0), Some(0.0), "under the lower leg");
    assert_eq!(at(&legs, &full, 3.0), None, "a convex stock has one layer");
}

/// A mesh with its facets the other way round has the same layers.
#[test]
fn a_mesh_that_is_inside_out_reads_the_same() {
    let full = slab(-10.0, 10.0, 0.0, 30.0);
    let turned: Vec<Triangle> = lying_channel().iter().map(|f| Triangle::new(f.a, f.c, f.b)).collect();
    assert_eq!(at(&full, &turned, 3.0), Some(20.0));
}

/// The leg over the hollow was cut away: the column stands to the lower leg, and
/// the declared material in the hollow is present up to the cut leg.
#[test]
fn a_hollow_under_a_cut_leg_is_a_gap() {
    let grid = Dexel::block(-10.0, -10.0, 10.0, 10.0, 30.0, 0.5).expect("grid");
    let left = grid.with_tops(&vec![10.0; grid.nx * grid.ny]);
    let gaps = DeclaredGaps::of(&grid, &slab(-10.0, 10.0, 0.0, 30.0), &lying_channel()).expect("readable");
    let filled = gaps.expect("a gap").fill(&left, Ok).expect("filled");
    let top = |x: f64| filled.top_at(filled.col(crate::geo2d::Point2::new(x, 0.25)).expect("on the grid"));
    assert_eq!([top(3.25), top(-7.25)], [20.0, 10.0]);
}
