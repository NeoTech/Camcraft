//! The maximum chip load that a tool states (`Tool::max_chip_load`, mm for each tooth)
//! as a limit of the feeds: one that the program gives is held to it, a typed one is
//! judged by the post (`chip_pair`). Every reader asks [`of`].
//!
//! A tool that states a maximum and no number of teeth cannot be judged: it gives no feed
//! above the start value of the kind. Only a lathe tool is exempt, by its kind.
//!
//! Provenance: our own rule; F = fz z n of any machining handbook.

use super::OpParams;
use super::origins::{self, Number};
use crate::commands::tool::clamp::whole_down;
use crate::posting;
use crate::tools::{Tool, ToolKind};

/// What a tool states of its maximum chip load.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Maximum {
    /// None, or its kind has no teeth that share a feed.
    None,
    /// mm for each tooth, and the teeth.
    Stated(f64, f64),
    /// The number of teeth is not known.
    NoTeeth,
}

/// A tool of a lathe: the work spins, and it feeds for each turn of the work.
pub(crate) fn of_a_lathe(kind: ToolKind) -> bool {
    matches!(kind, ToolKind::Turning | ToolKind::Groove | ToolKind::Thread | ToolKind::Form)
}

pub(crate) fn of(tool: &Tool) -> Maximum {
    let stated = tool.max_chip_load.filter(|v| v.is_finite() && *v > 0.0);
    match (stated, tool.flutes.filter(|z| *z > 0)) {
        (Some(_), _) if of_a_lathe(tool.kind) || !posting::spins_spindle(tool.kind) => Maximum::None,
        (Some(most), Some(teeth)) => Maximum::Stated(most, f64::from(teeth)),
        (Some(_), None) => Maximum::NoTeeth,
        (None, _) => Maximum::None,
    }
}

/// The highest whole feed of `tool` at `rpm`.
fn top(tool: &Tool, rpm: f64) -> Option<f64> {
    let Maximum::Stated(most, teeth) = of(tool) else { return None };
    (rpm.is_finite() && rpm > 0.0).then(|| whole_down(most * teeth * rpm))
}

/// Hold the cutting and the plunge feed of `p`, which `tool` gives, at `rpm`; `start`: the
/// start values of the kind.
pub(super) fn hold(p: &mut OpParams, tool: &Tool, rpm: Option<f64>, start: &OpParams) {
    if posting::feed_depends_on_spindle(p, Some(tool.kind)) {
        return;
    }
    // A Drill and a Thread run the feed that their tool states (`feed_rating`).
    let rated = matches!(p, OpParams::Drill { .. } | OpParams::Thread { .. });
    for n in [Number::Feed, Number::Plunge] {
        let most = if of(tool) == Maximum::NoTeeth && !rated { origins::number(start, n) } else { rpm.and_then(|rpm| top(tool, rpm)) };
        if let Some(most) = most.filter(|most| origins::number(p, n).is_some_and(|v| v > *most)) {
            origins::set(p, n, most);
        }
    }
}

/// Hold the feed of a suggestion, with a note.
pub(crate) fn hold_suggestion(s: &mut crate::cutting::Suggestion, tool: &Tool) {
    let Some(top) = top(tool, s.rpm).filter(|top| s.turning.is_none() && s.feed > *top) else { return };
    s.notes.push(format!("{:.0} mm/min held to {top:.0}: the tool states at most {} mm/tooth", s.feed, tool.max_chip_load.unwrap_or_default()));
    s.feed = top;
    if let Some(hole) = &mut s.hole {
        hole.plunge_feed = top;
    }
}
