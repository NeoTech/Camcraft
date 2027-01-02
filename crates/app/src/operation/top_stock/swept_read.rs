//! #7370: the capsules that the tool's disc sweeps along a plan, and the
//! stock read under them, for the level read of the 2D arms in place of the
//! plan's XY box. Provenance: our own design notes; the capsule of a chord
//! grown by the tool radius is standard computational geometry. No vendor
//! material.

use std::f64::consts::TAU;

use super::{LevelStock, Triangle, Point2, PriorCell, Toolpath, arc_radii, reads_new_source};
use crate::cl::{ArcPlane, Move};
use crate::geometry::Point3;
use crate::machining2d::capsule_region;
use crate::operation::OpParams;
use crate::stock_sim::{Capsule, SweptTop};
use crate::tools::ToolKind;

/// The path note when the sweep of a plan is too long to read, and stock
/// over the Top stands in its box.
pub(super) const BOX_READ_NOTE: &str = "Stock at start: the path is too long to read the stock along it, so the levels read the stock over \
     the whole box of the path. A pass at Top Z can run in air";

/// The most capsules one read holds: a bound of its memory (80 MB).
const MAX_CAPSULES: usize = 2_000_000;

/// The capsules that hold the tool's disc of radius `r` along `mv` in XY:
/// one for each chord, grown by the chord's sagitta on an XY arc that
/// turns by `turn` or less. `None` for a vertical-plane arc and an arc
/// with no radius.
pub(super) fn chord_sweeps(mv: &Move, r: f64, turn: f64) -> Option<Vec<Capsule>> {
    let chords = mv.chords(0.01);
    let extra = match mv.arc {
        None => 0.000_001, // Include sub-micron segments collapsed by capsule_region.
        Some(arc) if arc.plane.is_xy() => {
            let (radius, mismatch) = arc_radii(mv)?;
            // The chords span equal angles. Bound the actual sagitta even
            // if tessellation was capped.
            let half_angle = turn * 0.5 / chords.len() as f64;
            radius * (2.0 * (half_angle * 0.5).sin().powi(2)) + 2.0 * mismatch + 0.000_001
        }
        Some(_) => return None,
    };
    (!chords.is_empty()).then(|| chords.into_iter().map(|(a, b)| Capsule { a, b, r: r + extra }).collect())
}

/// The angle that an XY arc turns by, in its own direction. A full turn for
/// an arc that ends where it starts, and for a move that is no arc.
fn arc_turn(mv: &Move) -> f64 {
    let Some(arc) = mv.arc else { return TAU };
    let angle = |p: Point3| (p.y - arc.center.y).atan2(p.x - arc.center.x);
    let forward = if arc.ccw { angle(mv.to) - angle(mv.from) } else { angle(mv.from) - angle(mv.to) }.rem_euclid(TAU);
    if forward > 1e-9 { forward } else { TAU }
}

/// The capsule of a vertical-plane arc: its whole circle along its own
/// axis, at the middle of its travel across it, grown by half that travel.
fn upright_arc_sweep(mv: &Move, r: f64) -> Option<Capsule> {
    let arc = mv.arc?;
    let rad = arc_radii(mv)?.0;
    let (lo, hi) = (arc.center.x - rad, arc.center.x + rad);
    let across = |from: f64, to: f64| ((from + to) * 0.5, r + (to - from).abs() * 0.5);
    match arc.plane {
        ArcPlane::Xy => None,
        ArcPlane::Xz => {
            let (y, r) = across(mv.from.y, mv.to.y);
            Some(Capsule { a: Point2::new(lo, y), b: Point2::new(hi, y), r })
        }
        ArcPlane::Yz => {
            let (x, r) = across(mv.from.x, mv.to.x);
            Some(Capsule { a: Point2::new(x, lo), b: Point2::new(x, hi), r })
        }
    }
}

/// The highest stock that the tool's disc of radius `r` can meet along
/// `path`, rapids included, on the grid the program ahead leaves.
pub(super) fn sweep_top(path: &Toolpath, r: f64, prior: &mut PriorCell) -> SweptTop {
    sweep_top_within(path, r, prior, MAX_CAPSULES)
}

fn sweep_top_within(path: &Toolpath, r: f64, prior: &mut PriorCell, max: usize) -> SweptTop {
    let mut capsules = Vec::with_capacity(path.moves.len().min(max));
    for mv in &path.moves {
        match chord_sweeps(mv, r, arc_turn(mv)) {
            Some(chords) => capsules.extend(chords),
            None => match upright_arc_sweep(mv, r) {
                Some(c) => capsules.push(c),
                None => return SweptTop::NoReading,
            },
        }
        if capsules.len() > max {
            return SweptTop::TooLong;
        }
    }
    prior.swept_top(&capsules)
}

impl LevelStock<'_> {
    /// #7370: whether a Contour on a sketch contour, an open boundary or an
    /// open run reads the stock along `first`: the settings and the depth of
    /// [`reads_new_source`], and no move of `first` cuts into a part (the
    /// operation's own, or one of `others`, the setup's other parts). A
    /// drawing that does gave new gouge warnings under a lower first level.
    pub(in crate::operation) fn new_source_along(
        &self, params: &OpParams, area_is_default: bool, (center_cutting, kind): (bool, ToolKind), first: &Toolpath,
        others: [&[Triangle]; 2],
    ) -> bool {
        center_cutting
            && reads_new_source(params, area_is_default, kind, first, self.top, self.tool_r)
            && clears_the_parts(first, self.tool_r, [self.part, others[0], others[1]])
    }
}

/// Whether no move of `path` cuts into one of `parts`. Only the facets that
/// can stand over the lowest move, in the box of the path, are read, and of
/// these only the ones over the move and in the box of its sweep are clipped.
fn clears_the_parts(path: &Toolpath, r: f64, parts: [&[Triangle]; 3]) -> bool {
    let Ok(bounds) = super::swept_bounds(path, r) else {
        return false;
    };
    let lowest = path.moves.iter().map(|m| m.from.z.min(m.to.z)).fold(f64::INFINITY, f64::min) + PART_TOL;
    let near: Vec<Triangle> = parts.iter().flat_map(|p| p.iter()).filter(|t| can_meet(t, bounds, lowest)).copied().collect();
    path.moves.iter().all(|mv| {
        let low = mv.from.z.min(mv.to.z) + PART_TOL;
        chord_sweeps(mv, r - PART_TOL, arc_turn(mv)).is_some_and(|chords| {
            chords.into_iter().all(|c| {
                let sweep_box = (
                    Point2::new(c.a.x.min(c.b.x) - c.r, c.a.y.min(c.b.y) - c.r),
                    Point2::new(c.a.x.max(c.b.x) + c.r, c.a.y.max(c.b.y) + c.r),
                );
                let over: Vec<Triangle> = near.iter().filter(|t| can_meet(t, sweep_box, low)).copied().collect();
                over.is_empty()
                    || capsule_region(c.a, c.b, c.r)
                        .is_ok_and(|sweep| super::super::raw_top(&sweep, &over).is_ok_and(|top| top.is_none_or(|z| z <= low)))
            })
        })
    })
}

/// Whether a facet can stand over `low` in the box `at`. A facet with a
/// coordinate that is not a number can.
fn can_meet(t: &Triangle, at: (Point2, Point2), low: f64) -> bool {
    let all = |f: &dyn Fn(Point3) -> bool| f(t.a) && f(t.b) && f(t.c);
    !(all(&|p| p.z <= low)
        || all(&|p| p.x < at.0.x)
        || all(&|p| p.x > at.1.x)
        || all(&|p| p.y < at.0.y)
        || all(&|p| p.y > at.1.y))
}

/// How far (mm) the tool can touch the part's faces and still not cut them.
const PART_TOL: f64 = 0.02;

#[cfg(test)]
#[path = "swept_read_tests.rs"]
mod tests;
