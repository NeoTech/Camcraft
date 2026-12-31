//! #9909, #10070, #10093: the metal that a paired tap drill is read against, at
//! generation and in the later check against the kept parts.
//!
//! Provenance: our own design over the pair of `tap_pair` and the walls that
//! `camcraft_sim::stock_sim` reads. No vendor material consulted.

use std::ops::Range;

use camcraft_sim::stock_sim::{DrillCut, ThreadWall, other_wall, unthreaded_wall};

use super::OpParams;
use super::tap_pair::{TapPair, tip_on};
use crate::geometry::Triangle;
use crate::tools::Tool;

/// The metal round a hole: three lists of facets, each with the range of each
/// body in it (none: the list is one body).
pub(super) struct Metal<'a> {
    /// The operation's own source: the part, or the raw stock.
    pub source: (&'a [Triangle], &'a [Range<usize>]),
    /// The source is the part, and not the raw stock.
    pub part_solid: bool,
    /// The parts in the stock, for a stock source.
    pub kept: (&'a [Triangle], &'a [Range<usize>]),
    /// The parts beside the source. They are read as one body.
    pub beside: &'a [Triangle],
}

/// The bodies of a list. Ranges that do not cover each facet one time are not
/// used: no check would read a facet that is in no body.
fn bodies_of<'a>((facets, ranges): (&'a [Triangle], &[Range<usize>])) -> Vec<&'a [Triangle]> {
    let mut end = 0;
    let in_order = ranges.iter().all(|r| r.start == std::mem::replace(&mut end, r.end) && r.end >= r.start);
    if in_order && end == facets.len() {
        ranges.iter().filter_map(|r| facets.get(r.clone())).collect()
    } else {
        vec![facets]
    }
}

/// The allowance and `path` [`super::tap_core::acquit`] re-reads a paired
/// drill (`tool`, `params`) with, or `None` (full verdict). #9909: none
/// where the metal, in the frame of `path`, draws a hole of the operation at a
/// wall that the drill cuts and that is not its thread's, or (#10070) where the
/// drill cuts a piece of metal that is not the own piece of its thread, at the
/// operation's own place or at a copy of its pattern folder. A thread meets the
/// metal of all bodies.
///
/// #10093: a shoulder of one body is read from the mouth in another. The raw
/// stock is read alone: it is no finished part, and the wall of a cored blank
/// is no shoulder of the part in it.
#[must_use]
pub(super) fn on_path<'a>(
    pair: Option<&TapPair>,
    path: &'a crate::cl::Toolpath,
    (tool, params): (&Tool, &OpParams),
    metal: &Metal<'_>,
) -> Option<(f64, &'a crate::cl::Toolpath)> {
    let (Some(TapPair::Band { allow, holes, copies }), OpParams::Drill { .. }) = (pair, params) else { return None };
    let r = 0.5 * tool.diameter;
    // From the reduced drill, less what its own verdict lets pass.
    let ring = [r - 0.5 * allow, r].map(|r| r - crate::stock_sim::DEV_TOL);
    // The rise of the drill's point per mm of radius; 0 (a flat end) is stricter.
    let cot = crate::drilling::drill_point_length(tool).map_or(0.0, |l| l / r);
    let lists = [metal.source.0, metal.kept.0, metal.beside];
    let (mut parts, mut raw) = (bodies_of(metal.kept), bodies_of(metal.source));
    parts.push(metal.beside);
    if metal.part_solid {
        parts.append(&mut raw);
    }
    let own = [[0.0; 3]];
    let other = holes.iter().any(|(xy, walls)| {
        let tip = tip_on(&path.moves, *xy);
        own.iter().chain(copies).any(|s| {
            let (at, tip) = ([xy.x + s[0], xy.y + s[1]], tip + s[2]);
            let walls: Vec<ThreadWall> = walls.iter().map(|w| w.raised(s[2])).collect();
            let drill = DrillCut { r, reach: ring[0], tip, cot, tol: crate::stock_sim::DEV_TOL };
            unthreaded_wall(&lists, at, &walls, drill) || [&parts, &raw].into_iter().any(|bodies| other_wall(bodies, at, &walls, ring, tip))
        })
    });
    (!other).then_some((*allow, path))
}
