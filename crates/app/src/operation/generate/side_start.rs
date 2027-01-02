//! #8273: a 2D Contour that goes down on an arc is made with its usual start, and where that arc is posted as short chords, once more with each
//! ring started in the middle of a straight side (`machining2d::contour_start_arc`). There the arc is one G18 or G19 move.
//!
//! The second path is posted only where it has fewer chords, and its ways down into the stock are in no reading worse
//! (`camcraft_motion::ways_down`): not deeper, not more in all, not with more stock under the tool, and not with stock further in from its rim.
//! It is read in the most stock that can stand there, and the usual path in the least. It also has no more warnings of any kind, and nothing that
//! generation finds holds it where the usual path posts. A refusal of the usual path is the answer. One of the second path is not.
//!
//! Provenance: our own design notes; the shop rule is that an end mill does not go straight down into stock where it can go down on an arc
//! (machine-tool handbooks). No vendor material consulted.

use super::*;
use crate::operation::drill_prior::{self, PriorCell};
use crate::stock_sim::Columns;
use crate::verify::kind_and_move;
use camcraft_motion::entry_arc::OBLIQUE_ARC_NOTE;
use camcraft_motion::ways_down::{Bound, StartStock, WaysDown};

/// The sides of a ring that are tried, the longest first.
const SIDES: u8 = 2;

type Made = (Toolpath, Vec<Warning>);

/// The jobs of the second paths, and the stock that the paths are read in.
pub(in crate::operation) struct SideStart {
    jobs: Vec<GenJob>,
    /// The stock of the setup, before the program ahead. `None`: not stated.
    stock: Option<Vec<Triangle>>,
    /// The program ahead. `None`: there is one, and it cannot be read.
    ahead: Option<PriorCell>,
    tool_r: f64,
}

/// Does a level of this operation go down on an arc from a start that may move? The tabs are measured from the start, so it stays there.
fn asks(params: &OpParams) -> bool {
    let OpParams::Contour { entry, links, tab_count, .. } = params else { return false };
    let arc = Entry3D::Arc;
    (*entry == arc || links.transition == Some(arc)) && *tab_count == 0
}

/// The second jobs of `job`. `None` where its start stays. In a pattern folder each copy can stand over other stock, and the path is one. On a
/// tilted plane the stock is not read. The ways down are read as the cut of a flat end, and another tool leaves more stock in its corners.
pub(super) fn of(world: &World, op: &Operation, op_name: &str, job: &GenJob) -> Option<Box<SideStart>> {
    let flat = job.tool.kind == crate::tools::ToolKind::EndMill && job.tool.corner_r == 0.0;
    if !asks(&op.params) || !flat || job.frame.is_some() || crate::pattern_folder::folder_of_member(world, op_name).is_some() {
        return None;
    }
    let from_side = |side: u8| {
        let mut op = op.clone();
        if let OpParams::Contour { links, .. } = &mut op.params {
            links.approach.arc_side = side;
        }
        super::super::collect_job(world, &op, op_name).ok()
    };
    let tool_r = job.tool.diameter * 0.5;
    let ahead = || PriorCell::new(drill_prior::stage(world, op_name, op.setup.as_deref(), tool_r, false, (true, true)).0);
    Some(Box::new(SideStart {
        jobs: (1..=SIDES).filter_map(from_side).collect(),
        stock: job.stock_facets.clone().or_else(|| matches!(job.src, SrcRef::Stock).then(|| job.material.facets.clone())),
        // A carried stock is stated as a box round it. What it lacks is known from the program ahead only.
        ahead: job.stock_doubt.is_none().then(ahead).filter(|a| job.stock_cover_carried.is_none() || a.has_ahead()),
        tool_r,
    }))
}

impl SideStart {
    /// The first of the second paths that is better than `usual`, or `usual`. Only a path with the chords has a second one.
    pub(in crate::operation) fn better_of(self: Box<Self>, usual: Made) -> Result<Made, GenError> {
        if !usual.0.notes.iter().any(|n| n == OBLIQUE_ARC_NOTE) {
            return Ok(usual);
        }
        let Self { jobs, stock, mut ahead, tool_r } = *self;
        let known = ahead.as_mut().is_some_and(|a| !a.has_ahead() || a.get().is_some());
        let left = ahead.as_mut().and_then(|a| a.get().cloned());
        let sure = ahead.as_mut().and_then(|a| a.sure().cloned());
        let (left, sure) = (left.as_ref().map(Columns::of_grid), sure.as_ref().map(Columns::of_grid));
        let stock = StartStock { facets: stock.as_deref(), left: left.as_ref(), sure: sure.as_ref(), known };
        let old = WaysDown::read(&usual.0, tool_r, &stock, Bound::Least);
        for job in jobs {
            match super::run_one(job) {
                Ok(next) if no_more_said(&next, &usual) && WaysDown::read(&next.0, tool_r, &stock, Bound::Most).is_better_than(&old) => return Ok(next),
                Err(GenError::Cancelled) => return Err(GenError::Cancelled),
                _ => {}
            }
        }
        Ok(usual)
    }
}

/// `next` has no more warnings of any kind than `usual`, and nothing holds it where `usual` posts.
fn no_more_said(next: &Made, usual: &Made) -> bool {
    let holds = |(path, warns): &Made| crate::operation::member::held(path, warns);
    let count = |(_, warns): &Made, kind| warns.iter().filter(|w| kind_and_move(w).0 == kind).count();
    let more = |w: &Warning| { let (kind, _) = kind_and_move(w); count(next, kind) > count(usual, kind) };
    !next.1.iter().any(more) && (holds(usual) || !holds(next))
}

#[cfg(test)]
#[path = "side_start_tests.rs"]
mod tests;
