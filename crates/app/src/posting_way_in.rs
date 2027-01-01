//! The moves of a section that are in no path (#10170): the way from the end of the section before to
//! its first place, and the lift after its last cut. The post script writes them.
//!
//! ## All the ways, and not the way of one post
//!
//! Our posts do not take one way. They go across at the clearance height, at the first point, at the height
//! where the last cut ended (a post with no Z move before the first X Y), or at the top of the travel; they come down with a new tool over the last place or over the first one; and some go
//! to the clearance height first where the first point is higher (a drill with its R plane over the
//! clearance). So each of these is read, for each post:
//!
//! - **across** at each height from the lowest of them to the highest;
//! - **the whole way down** over the last place, and over the first place, from over the steel;
//! - **the lift** straight up over the last cut.
//!
//! A post that always goes across at the top of its travel (`at_top`) has the ways down and the lift.
//! The test `every_post` compares this with the posted text of each mill post.
//!
//! - **From a place that the document does not state** the line across is not known. It is not read here:
//!   [`Section::comes_from_nowhere`] says that there is one, and the question asks by the place of the
//!   steel. A tool change is such a place: a post can send X and Y to a stored point for it, and an
//!   operator who changes the tool by hand can move the axes. After a stop the height is not known too.
//! - **A tool that leans** at the start or at the end: each height of the way down and of the lift, in
//!   each pose between the upright one and that one.
//!
//! Provenance: our own reading of our own posts (`xyFirst` and `traverseZ` in `assets/posts`); no
//! vendor material.

use super::{Section, Start, upright};
use crate::cl::{Move, MoveKind, Toolpath as ClPath};
use crate::geometry::Point3;

const UP: [f64; 3] = [0.0, 0.0, 1.0];
/// The step between two poses of a turn, degrees.
const POSE_STEP: f64 = 1.0;

fn at(p: Point3, z: f64) -> Point3 {
    Point3::new(p.x, p.y, z)
}

/// The rapids through these points, or nothing.
fn rapids(points: &[Point3], axis: Option<[f64; 3]>) -> ClPath {
    let moves = points.windows(2).filter(|p| p[0] != p[1]).map(|p| Move { axis, ..Move::new(MoveKind::Rapid, p[0], p[1], None) }).collect();
    ClPath { moves, ..ClPath::default() }
}

fn unit(v: [f64; 3]) -> Option<[f64; 3]> {
    let long = v[0].hypot(v[1]).hypot(v[2]);
    (long > 1e-9).then(|| v.map(|c| c / long))
}

/// The poses from `a` to `b` on the short way, both ends with them.
fn between(a: [f64; 3], b: [f64; 3]) -> Vec<[f64; 3]> {
    let angle = (0..3).map(|k| a[k] * b[k]).sum::<f64>().clamp(-1.0, 1.0).acos();
    // Straight down has no one short way: over Y, as an A turns.
    let side = unit([0, 1, 2].map(|k| b[k] - a[k] * angle.cos())).unwrap_or([0.0, -1.0, 0.0]);
    let steps = (angle.to_degrees() / POSE_STEP).ceil().max(1.0) as usize;
    let turned = (0..=steps).map(|i| angle * i as f64 / steps as f64);
    turned.map(|t| [0, 1, 2].map(|k| a[k] * t.cos() + side[k] * t.sin())).collect()
}

/// The poses from the upright tool to `pose`: the two rotaries together, and one after the other.
fn poses(pose: [f64; 3]) -> Vec<[f64; 3]> {
    let mut all = between(UP, pose);
    if pose[0].abs() > 1e-6 && pose[1].abs() > 1e-6 {
        for first in [[0.0, pose[1], pose[2]], [pose[0], 0.0, pose[2]]].into_iter().filter_map(unit) {
            all.extend(between(UP, first));
            all.extend(between(first, pose));
        }
    }
    all
}

impl Section {
    /// The lowest height at which a post goes across into this section. NaN when nobody can say.
    pub(crate) fn low(&self) -> f64 {
        let last = match self.start {
            Start::At(a) => a.z,
            Start::Unknown => f64::NAN,
            // Nobody says where the operator left Z.
            Start::AfterStop => return f64::NAN,
        };
        if self.clearance.is_nan() { f64::NAN } else { self.clearance.min(last) }
    }

    /// The first places of the path: where its first move starts, and where a first rapid ends.
    pub(crate) fn first_places(&self) -> Vec<Point3> {
        let Some(first) = self.path.as_ref().ok().and_then(|p| p.moves.first()) else { return Vec::new() };
        if first.kind == MoveKind::Rapid && first.to != first.from { vec![first.from, first.to] } else { vec![first.from] }
    }

    /// The moves beside the path, for steel that ends at Z `top`: over that height the tool meets
    /// nothing of it. `band`: the length of the shortest part of the tool, so that no steel is between
    /// two heights that are read. None of them on a machine that does not go over the work.
    pub(crate) fn beside(&self, top: f64, band: f64) -> Vec<ClPath> {
        let Ok(path) = &self.path else { return Vec::new() };
        let (Some(first), Some(last)) = (path.moves.first(), path.moves.last()) else { return Vec::new() };
        if !self.over {
            return Vec::new();
        }
        let places = self.first_places();
        let (own, low) = (self.clearance, self.low());
        let across = places.iter().fold(own, |z, p| z.max(p.z));
        let from = if let Start::At(a) = self.start { a.z } else { f64::NAN };
        let high = (top + 1.0).max(across).max(last.to.z).max(from);
        let mut out = Vec::new();
        for p in &places {
            let floor = p.z.min(if self.at_top { own } else { low });
            out.push(rapids(&[at(*p, high), at(*p, floor)], None));
        }
        if let (Start::At(a), false) = (self.start, self.at_top) {
            out.push(rapids(&[at(a, high), at(a, low)], None));
            let stated = places.iter().map(|p| p.z).chain([own, a.z]).filter(|z| *z >= low);
            let heights = ladder(low, across.max(a.z), band, stated.collect());
            for p in &places {
                out.extend(heights.iter().map(|z| rapids(&[at(a, *z), at(*p, *z)], None)));
            }
        }
        // A post can go down to the clearance height after the last cut, before it lifts.
        let end = last.to;
        out.push(rapids(&[at(end, if self.at_top { end.z } else { end.z.min(own) }), at(end, high)], None));
        // The post can turn the tool over the place where the first move starts, or where it ends.
        for (mv, p) in places.iter().map(|p| (first, *p)).chain([(last, end)]) {
            if let Some(pose) = mv.axis.filter(|_| !upright(mv)) {
                let (lo, hi) = (p.z.min(own), high.max(p.z + 1.0));
                out.extend(poses(pose).into_iter().map(|a| rapids(&[at(p, hi), at(p, lo)], Some(a))));
            }
        }
        out.retain(|p| !p.moves.is_empty());
        out
    }

    /// Does the section go across from a place that the document does not state, under `top`?
    pub(crate) fn comes_from_nowhere(&self, top: f64) -> bool {
        let low = self.low();
        (!matches!(self.start, Start::At(_)) || self.new_tool) && !self.at_top && (top > low || low.is_nan())
    }
}

/// The heights from `low` to `high`, not more than `band` apart, with the stated ones.
fn ladder(low: f64, high: f64, band: f64, mut stated: Vec<f64>) -> Vec<f64> {
    let step = if band.is_finite() { band.max(0.1) } else { 1.0 };
    let steps = ((high - low) / step).ceil().clamp(0.0, 10_000.0) as usize;
    stated.extend((0..=steps).map(|i| (low + step * i as f64).min(high)));
    stated.sort_by(f64::total_cmp);
    stated.dedup();
    stated
}

#[cfg(test)]
mod tests {
    use super::{between, ladder, poses};

    #[test]
    fn the_heights_have_no_gap_that_a_band_does_not_fill() {
        assert_eq!(ladder(20.0, 35.0, 6.0, vec![20.0, 35.0, 30.0]), [20.0, 26.0, 30.0, 32.0, 35.0]);
        assert_eq!(ladder(20.0, 20.0, 6.0, vec![20.0]), [20.0]);
    }

    #[test]
    fn the_poses_go_from_upright_to_the_last_one_also_straight_down() {
        let down = between([0.0, 0.0, 1.0], [0.0, 0.0, -1.0]);
        assert!((down[down.len() - 1][2] + 1.0).abs() < 1e-9 && down.iter().any(|a| (a[1] + 1.0).abs() < 1e-3), "{down:?}");
        let both = poses([0.5, 0.5, 0.5_f64.sqrt()]);
        assert!(both.iter().all(|a| (a[0].hypot(a[1]).hypot(a[2]) - 1.0).abs() < 1e-9));
        assert!(both.iter().any(|a| a[0].abs() < 1e-9 && a[1] > 0.5) && both.iter().any(|a| a[1].abs() < 1e-9 && a[0] > 0.5));
    }
}
