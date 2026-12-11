//! #6534 pins: the depth ladder reads a bounded number of planes for a whole-model ring that is
//! clear of the part, and refuses by name when its work budget is spent.
//! Provenance: synthetic box meshes with subdivided walls; no vendor material consulted.

use super::planes::{FRESH_READS, MAX_PLANE_WORK, PROVEN_FLANK_READS, Sections, flank_planes};
use crate::geo2d::{Loop, Point2, Region};
use crate::geometry::{Point3, Triangle, cube};
use crate::links::Links;
use crate::machining2d::{ContourParams, Lead, Side, contour_whole_bodies};
use crate::machining3d::Entry3D;

/// A closed box `[0,w] x [0,d] x [0,h]` whose four walls are cut into `strips` horizontal bands
/// at distinct heights (a dense mesh: `strips + 1` vertex heights, as a modelled thread has).
fn dense_box(w: f64, d: f64, h: f64, strips: usize) -> Vec<Triangle> {
    let p = |x: f64, y: f64, z: f64| Point3::new(x, y, z);
    let corners = [(0.0, 0.0), (w, 0.0), (w, d), (0.0, d)];
    let zs: Vec<f64> = (0..=strips).map(|i| h * i as f64 / strips as f64 + 1e-4 * ((i * 7919) % 13) as f64 * f64::from(i > 0 && i < strips)).collect();
    let mut f = Vec::new();
    for k in 0..4 {
        let ((x0, y0), (x1, y1)) = (corners[k], corners[(k + 1) % 4]);
        for pair in zs.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            f.push(Triangle::new(p(x0, y0, a), p(x1, y1, a), p(x1, y1, b)));
            f.push(Triangle::new(p(x0, y0, a), p(x1, y1, b), p(x0, y0, b)));
        }
    }
    let c = |k: usize, z: f64| p(corners[k].0, corners[k].1, z);
    f.push(Triangle::new(c(0, h), c(1, h), c(2, h)));
    f.push(Triangle::new(c(0, h), c(2, h), c(3, h)));
    f.push(Triangle::new(c(0, 0.0), c(2, 0.0), c(1, 0.0)));
    f.push(Triangle::new(c(0, 0.0), c(3, 0.0), c(2, 0.0)));
    f
}

fn params(side: Side, top_z: f64, bottom_z: f64) -> ContourParams {
    ContourParams {
        tool_diameter: 6.0,
        stock_to_leave: 0.0,
        clearance_z: 35.0,
        retract_z: 25.0,
        top_z,
        bottom_z,
        stepdown: 2.0,
        feed: 1200.0,
        plunge_feed: 400.0,
        climb: true,
        side,
        lead: Lead::None,
        tolerance: 0.01,
        tab_count: 0,
        tab_width: 0.0,
        tab_height: 0.0,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        blend_turns: false,
        blend_radius: None,
        links: Links::PLANAR,
        picks: Default::default(),
        stock_footprint: None,
    }
}

fn rect(w: f64, d: f64) -> Region {
    let pts = vec![Point2::new(0.0, 0.0), Point2::new(w, 0.0), Point2::new(w, d), Point2::new(0.0, d)];
    Region::new(vec![Loop::new(pts).expect("loop")]).expect("region")
}

#[test]
fn whole_model_outside_ring_clear_of_a_dense_mesh_reads_a_bounded_number_of_planes() {
    // 2000 wall strips = 2001 distinct vertex heights; 5 stepdown levels. Before #6534 every
    // level read 256 flank planes (1300+ readings of a 16k-facet part); now a proven-clear ring
    // reads the tip plane and an even sample of PROVEN_FLANK_READS flank planes per level.
    let facets = dense_box(30.0, 40.0, 10.0, 2000);
    let bodies = [0..facets.len()];
    let p = params(Side::Outside, 10.0, 0.0);
    FRESH_READS.with(|c| c.set(0));
    let path = contour_whole_bodies(&rect(30.0, 40.0), &facets, &bodies, &p).expect("a clear outside contour generates");
    assert!(!path.moves.is_empty(), "the contour cuts");
    let reads = FRESH_READS.with(std::cell::Cell::get);
    eprintln!("fresh plane reads: {reads}");
    // levels (5) x (tip + sampled flank) + the reach/first-split reads: far below 5 x 256.
    assert!(reads <= 5 * (PROVEN_FLANK_READS + 1) + 40, "fresh plane reads {reads}");
}

#[test]
fn plane_work_budget_refuses_by_name() {
    let facets = cube(Point3::new(0.0, 0.0, 0.0), Point3::new(10.0, 10.0, 10.0)).facets.to_vec();
    let bodies = [0..facets.len()];
    let mut sec = Sections::with_budget(&facets, &bodies, 2 * facets.len());
    assert!(sec.at(3.0).is_ok());
    assert!(sec.at(4.0).is_ok());
    let why = sec.at(5.0).err().expect("the third fresh plane is over budget").to_string();
    assert!(why.contains("work budget"), "named refusal: {why}");
    assert!(sec.readable(6.0).is_err(), "a readable-only reading spends the same budget");
    // A plane read before the budget ran out stays readable (cached).
    assert!(sec.at(3.0).is_ok());
    assert!(MAX_PLANE_WORK >= 10_000_000, "the shipped budget leaves ordinary parts alone");
}

#[test]
fn flank_samples_cover_the_window_ends_and_unproven_rings_keep_the_lowest() {
    let heights: Vec<f64> = (0..1000).map(f64::from).collect();
    let proven = flank_planes(&heights, 10.5, 900.5, true, 256);
    assert_eq!(proven.len(), PROVEN_FLANK_READS);
    assert_eq!((proven[0], proven[proven.len() - 1]), (11.0, 900.0));
    let unproven = flank_planes(&heights, 10.5, 900.5, false, 256);
    assert_eq!(unproven.len(), 256);
    assert_eq!(unproven[0], 11.0);
    let few = flank_planes(&heights, 10.5, 14.5, true, 256);
    assert_eq!(few, vec![11.0, 12.0, 13.0, 14.0], "a small window is read whole");
}
