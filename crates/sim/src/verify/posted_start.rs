//! #10187: a path with its first rapid as the post sends it, from the clearance height down - our own reading of the posts' opening order (Z to the clearance, X/Y at that height, then the first move); no vendor material consulted.
//!
//! A path can open with a rapid that goes nowhere: a Multi-Axis Contour states
//! the tool pose at its Retract height that way. The post writes the end of a
//! move alone. So the machine comes to that point from the clearance height, at
//! rapid. The rapid laws read a way: a rapid of no length has none, and a rapid
//! up is a way out of a cut that was never made. Both pass. The laws
//! must read the way down that the program has.

use super::types::{Mode, Warning};
use super::upright::is_upright;
use crate::cl::{Move, MoveKind, Toolpath, normalize_axis};

/// Travel in X/Y under which the first rapid only moves along Z, mm.
const STANDS: f64 = 1e-6;

/// `path` with its first rapid from `height` down to its end, or `None` where
/// the path already states what the post sends: the first rapid starts at or
/// over `height`, or ends there, or goes across (the laws read such a rapid at its lowest
/// height along its whole length, which is the stricter reading). `None` too
/// where a coordinate of its start or its end is not finite: a good height
/// written over a bad one hides it from the law that names it.
///
/// Only the start of move 0 differs, so each index, cycle and note of the
/// answer is that of `path`. It is for the laws: no path is stored or posted
/// from it.
#[must_use]
pub fn posted_start(path: &Toolpath, height: f64) -> Option<Toolpath> {
    let first = path.moves.first()?;
    let across = (first.to.x - first.from.x).hypot(first.to.y - first.from.y);
    let along_z = first.kind == MoveKind::Rapid && first.arc.is_none() && across <= STANDS;
    let finite = height.is_finite() && first.from.is_finite() && first.to.is_finite();
    if !along_z || !finite || first.from.z >= height || first.to.z >= height {
        return None;
    }
    let mut posted = path.clone();
    posted.moves.first_mut()?.from.z = height;
    Some(posted)
}

/// Leave the first rapid of `posted` ([`posted_start`]'s answer) to the law of
/// the leaning tool ([`super::leaning_stack_hits`]) where its tool leans: take
/// the finding of the column law on it out of `warns`. Run that law after it.
///
/// The column law reads a rapid down as an upright disc about the tip, under the
/// highest point of the stock. The re-reads that know the stock's own shape are
/// for an upright tool. So a leaning tool that comes down in a channel of the
/// raw stock stayed named. The other law reads the tool as it leans, against the
/// raw stock, the program ahead and a carried stock; a stock whose shape is not known
/// stands whole. It does not read the undercut and the rotary modes, and this one leaves a tool
/// that stands upright and an axis that is no direction to the column law: these keep their finding.
pub fn leave_to_the_leaning_law(posted: &Toolpath, mode: Mode, warns: &mut Vec<Warning>) {
    let axis = posted.moves.first().and_then(|m| m.axis).and_then(normalize_axis);
    let read = !matches!(mode, Mode::Undercut | Mode::Radial | Mode::Rotary | Mode::Revolve);
    if read && axis.is_some_and(|a| !is_upright(&a)) {
        warns.retain(|w| !matches!(w, Warning::RapidInStock { at: 0 }));
    }
}

/// The way down of `posted` ([`posted_start`]'s answer) with the head in its turn (#10260): from upright at
/// the clearance height to its lean at the end of the first rapid, or `None` where that rapid does not lean.
///
/// A post can write the rotary words in the block that goes down. The tool then turns while it goes, and it meets steel
/// that the tool with its lean held goes past. The laws start the first move of a path on its own axis. So the answer
/// has two moves: a stand of no length, upright, and the way. Each finding on it is one on move 0 of the path
/// ([`on_first_move`]).
#[must_use]
pub fn turning_start(posted: &Toolpath) -> Option<Toolpath> {
    let way = *posted.moves.first()?;
    way.axis.and_then(normalize_axis).filter(|a| !is_upright(a))?;
    let stand = Move { to: way.from, axis: Some([0.0, 0.0, 1.0]), ..way };
    Some(Toolpath::new(vec![stand, way]))
}

/// A finding on [`turning_start`]'s answer as one on the path that it is from.
#[must_use]
pub fn on_first_move(w: Warning) -> Warning {
    match w {
        Warning::FixtureHit { fixture_part, .. } => Warning::FixtureHit { at: 0, fixture_part },
        other => other,
    }
}

#[cfg(test)]
#[path = "posted_start_tests.rs"]
mod tests;
