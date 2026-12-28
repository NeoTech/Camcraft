//! "Use suggestion" on an operation page (owner's rule, 22 Dec: an
//! operation page does not edit the tool; the joiner's walk of 23 Dec): the
//! suggestion becomes THIS operation's own speed and feeds, in the page's
//! draft (one undo step at Apply). Every feed that posts follows it - the
//! cutting feed takes the suggested F, and a plunge, ramp or helix feed
//! above it comes down to it - so our own suggestion never trips our own
//! chip check. "Save in the tool" stays the quiet second way: main's
//! `ApplyCuttingData`, which writes the tool's row for the material and so
//! moves every operation on that tool without a speed of its own.
//! Provenance: our own page law over `camcraft_app::cutting::suggest_for`.

use camcraft_app::cutting::{self, Suggestion};
use camcraft_app::model;
use camcraft_app::operation::OpParams;

use crate::state::State;

/// The button: the suggestion for this operation only.
pub(crate) const USE: &str = "Use suggestion";
/// The quiet link: the suggestion into the tool's row.
pub(crate) const SAVE: &str = "Save in the tool";

/// `params` with the suggestion as the operation's own feeds: a hole cycle
/// posts its plunge feed, so both its feeds take F; a milling kind's cutting
/// feed takes F, and its plunge, ramp and helix feeds stay unless above F.
#[must_use]
pub(crate) fn own_params(params: &OpParams, s: &Suggestion) -> OpParams {
    let mut p = params.clone();
    if let Some((feed, plunge)) = camcraft_app::cutting_hole::hole_feeds_mut(&mut p) {
        (*feed, *plunge) = (s.feed, s.feed);
        return p;
    }
    if let Some(feed) = cutting::feed_mut(&mut p) {
        *feed = s.feed;
    }
    let cap = |v: &mut f64| {
        if v.is_finite() && *v > s.feed {
            *v = s.feed;
        }
    };
    match &mut p {
        OpParams::Face { plunge_feed, .. }
        | OpParams::Contour { plunge_feed, .. }
        | OpParams::Pocket { plunge_feed, .. }
        | OpParams::Adaptive2D { plunge_feed, .. }
        | OpParams::Offset2D { plunge_feed, .. }
        | OpParams::Circular { plunge_feed, .. }
        | OpParams::Slot { plunge_feed, .. }
        | OpParams::TrochoidalSlot { plunge_feed, .. }
        | OpParams::Pocket3D { plunge_feed, .. }
        | OpParams::Bore { plunge_feed, .. } => cap(plunge_feed),
        _ => {}
    }
    if let Some(links) = p.links_mut() {
        // 0 is "Auto" (the cutting or plunge feed): it follows on its own.
        cap(&mut links.approach.ramp_feed);
        cap(&mut links.approach.plunge_feed);
    }
    p
}

/// Operations other than `name` on `tool` without a speed of their own: the
/// ones a write to the tool's row moves.
pub(crate) fn others_on(state: &State, name: &str, tool: &str) -> usize {
    camcraft_app::setup::operation_order(&state.world)
        .into_iter()
        .filter(|(n, _)| n != name)
        .filter_map(|(_, e)| model::operation_of(&state.world, &e))
        .filter(|op| op.tool == tool && op.spindle_rpm.is_none())
        .count()
}

#[cfg(test)]
mod tests {
    use super::*;
    use camcraft_app::operation::{self, OpType};

    fn suggestion(feed: f64) -> Suggestion {
        Suggestion {
            tool: "T".into(),
            material: camcraft_app::tools::WorkMaterial::MildSteel,
            tool_material: camcraft_app::tools::ToolMaterial::Carbide,
            vc: 100.0,
            fz: 0.05,
            thinning: None,
            rpm: 5000.0,
            feed,
            notes: Vec::new(),
            turning: None,
            hole: None,
        }
    }

    /// The suggested feed is the cutting feed, and a plunge feed above it comes down to it.
    #[test]
    fn a_suggestion_lowers_a_plunge_feed_that_is_above_it() {
        let mut params = operation::seed_params(OpType::Contour.ordinal());
        if let OpParams::Contour { plunge_feed, .. } = &mut params {
            *plunge_feed = 900.0;
        }
        let own = own_params(&params, &suggestion(300.0));
        assert_eq!(cutting::feed_of(&own), Some(300.0));
        let OpParams::Contour { plunge_feed, .. } = own else { panic!("a contour") };
        assert_eq!(plunge_feed, 300.0);
    }
}
