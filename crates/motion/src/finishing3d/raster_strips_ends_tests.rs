//! #8061: with a start pick or a boundary pass the second look keeps to the
//! gaps between two runs, so the ends that those two read do not move.
//!
//! Provenance: the fixtures of `raster_strips_tests`.

use crate::cl::{MoveKind, PathBuilder, Toolpath};
use crate::geo2d::Point2;
use crate::path_picks::PathPick;

use super::boundary_pass::parallel_with_boundary;
use super::params::{Finish3DParams, FinishPattern};
use super::raster::{parallel_with_angle, raster_pass_seamed};
use super::raster_seam::RasterSeam;
use super::raster_strips_tests::{added, before, p3, params, pocket, R};
use super::support::build_sups;

#[test]
fn a_picked_start_keeps_the_ends_it_reads() {
    // At 37 degrees the block's corners hold short lines outside the
    // march's own: they would move the raster's first and last sample.
    let (f, p) = (pocket(4.0, 72.0), Finish3DParams { waterlines: false, ..params(FinishPattern::Parallel) });
    let sups = build_sups(&f, R);
    let dir = super::finish_seam::parallel_direction(37.0);
    let pass = |seam: &RasterSeam, strips: bool| {
        let mut b = PathBuilder::approached(p3(0.0, 0.0, p.clearance_z));
        let ends = raster_pass_seamed(&mut b, &p, R, &sups, dir, false, p.tolerance, seam, None, None, strips).expect("pass").expect("ends");
        (ends, b.finish())
    };
    let none = RasterSeam::default();
    let (auto, _) = pass(&none, false);
    assert_ne!(pass(&none, true).0, auto, "the fixture has ground outside the march's lines");
    let at = PathPick::xy(Point2::new(auto.start.x, auto.start.y));
    let seam = RasterSeam { start: Some(at), exit: None };
    let ((old, a), (new, b)) = (pass(&seam, false), pass(&seam, true));
    assert_eq!(old, new, "the picked raster starts and ends where it did");
    assert!(added(&a, &b, "picked") > 0, "and still cuts the strips between its runs");
}

#[test]
fn a_boundary_pass_is_not_given_ground_outside_its_rectangle() {
    // A rib 0.4 mm thick stands 4 mm beside the block: the march's first
    // questions step over it, so the pass's rectangle is the block's.
    let mut f = pocket(4.0, 72.0);
    f.extend_from_slice(&crate::geometry::cube(p3(-4.4, 0.0, 0.0), p3(-4.0, 16.0, 12.0)).facets);
    let p = Finish3DParams { waterlines: false, ..params(FinishPattern::Parallel) };
    let rib = |t: &Toolpath| t.moves.iter().filter(|m| m.kind == MoveKind::Feed && m.to.x < -3.0 && m.to.x != m.from.x).count();
    let floor = |t: &Toolpath| t.moves.iter().filter(|m| m.kind == MoveKind::Feed && m.to.z == 10.0 && m.from.z == 10.0).count();
    let (old, plain) = (before(&f, &p, 0.0), parallel_with_angle(&f, &p, 0.0).expect("plain"));
    assert!(rib(&old) == 0 && rib(&plain) >= 20, "the march steps over the rib, the second look finds it: {}", rib(&plain));
    let bounded = parallel_with_boundary(&f, &p, 0.0, 500.0).expect("bounded");
    assert_eq!(rib(&bounded), 0, "no line leaves the rectangle that the boundary pass went round");
    assert!(floor(&old) == 0 && floor(&bounded) >= 10, "the strips between two runs are cut: {}", floor(&bounded));
}
