//! #8738: a new arc beside a corner of the wall.
//!
//! A round tool leaves stock in a corner on lines too, and more of it with a blend.
//! So there an arc that is in the tolerance off its lines can still leave more than the
//! tolerance on the wall. Such an arc stays the lines, if it leaves more than they do.
//! The most stock is in the corner itself, so only the corners of the wall are read.
//!
//! Provenance: elementary circle geometry; no vendor material consulted.

use std::f64::consts::TAU;

use crate::cl::Move;
use crate::geo2d::Point2;

use super::super::contour::ContourParams;
use super::super::ring::dist;
use super::{same, xy};

/// Whether `arc` in the place of `lines` leaves more than the tolerance in one of the
/// `corners` of the wall, and more than the lines leave there.
pub(super) fn leaves_more(corners: &[Point2], arc: &Move, lines: &[Move], p: &ContourParams) -> bool {
    let tool = 0.5 * p.tool_diameter + p.stock_to_leave;
    corners.iter().any(|&w| {
        let now = to_arc(w, arc) - tool;
        // A corner that is farther away is not of this cut.
        now > p.tolerance + same(p.tolerance) && now < tool && {
            let before = lines.iter().map(|m| to_line(w, m)).fold(f64::INFINITY, f64::min) - tool;
            now > before + same(p.tolerance)
        }
    })
}

fn to_line(w: Point2, m: &Move) -> f64 {
    let (a, b) = (xy(m.from), xy(m.to));
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let t = (((w.x - a.x) * dx + (w.y - a.y) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
    dist(w, Point2::new(a.x + dx * t, a.y + dy * t))
}

fn to_arc(w: Point2, m: &Move) -> f64 {
    let (a, b) = (xy(m.from), xy(m.to));
    let ends = dist(w, a).min(dist(w, b));
    let Some(arc) = m.arc else { return ends };
    let c = arc.center;
    let turn = |q: Point2| {
        let by = (q.y - c.y).atan2(q.x - c.x) - (a.y - c.y).atan2(a.x - c.x);
        if arc.ccw { by } else { -by }.rem_euclid(TAU)
    };
    if turn(w) <= turn(b) { (dist(w, c) - dist(a, c)).abs().min(ends) } else { ends }
}

#[cfg(test)]
#[path = "contour_new_arc_corners_tests.rs"]
mod tests;
