//! The post gate's workholding law over one tangent arc or line lead of
//! Rotary Flow or Rotary Guided (#8079): the kernel hands each lead's own
//! moves here before it writes them (`multiaxis::LeadSteel`), and a lead
//! that strikes is not written - the pass keeps lead-off's plunge or lift.
//!
//! One law, one verdict: `fixture_struck::path_hits`, the per-op check the
//! post gate and generation's own warnings run, on the same boxes (turning
//! and fixed), the same band stack with the spindle housing, the same
//! rotary axis and the same meshes. On the spindle's C the moves carry
//! their C words first, as the finished program does; a lead C cannot hold
//! (its tips leave the tool's radial, as along a helical pass) is not
//! written either, workholding or none, as the stamp would refuse the
//! whole op. Where the gate reads what a lead alone does not hold - fixed
//! steel on stacked rotaries, by the whole program's track - no lead is
//! proved clear.
//!
//! Provenance: our own wiring of our own laws; no vendor material consulted.

use crate::cl::Toolpath;
use crate::fixture::{FixtureBox, MeshedFixture};
use crate::machine::AxisLimits;
use crate::verify::{self, FixturePart, Warning};

/// The workholding, the tool and the axis the post gate judges the op by.
#[derive(Clone, Copy, Debug)]
pub(in crate::operation) struct LeadGate<'a> {
    pub tool: (&'a crate::tools::ToolGeom, &'a camcraft_tools::holder_profile::HolderStack),
    /// The boxes that turn with the part, and those that stand still.
    pub steel: (&'a [FixtureBox], &'a [FixtureBox]),
    pub axis: (Option<verify::RotaryAxis>, bool),
    pub spindle: Option<(f64, f64)>,
    pub meshes: &'a [MeshedFixture],
    pub machine: Option<&'a (String, Vec<AxisLimits>)>,
    /// The spindle line C turns the part about, the kind's tolerance and name.
    pub stamp: (Option<crate::multiaxis::axis::Axis>, f64, &'static str),
}

impl<'a> LeadGate<'a> {
    /// The law as the kernel takes it; nothing with no workholding and no
    /// spindle C to hold the lead's pose.
    pub(in crate::operation) fn law(&'a self) -> Option<&'a dyn crate::multiaxis::LeadSteel> {
        (!self.steel.0.is_empty() || !self.steel.1.is_empty() || self.stamp.0.is_some()).then_some(self)
    }

    /// Whether two rotaries or more turn the work: the gate then may judge
    /// the fixed boxes along the track of the whole program (#1973).
    fn stacked(&self) -> bool {
        self.machine.is_some_and(|(_, r)| r.iter().filter(|a| a.rotary && a.turns_part == Some(true)).count() > 1)
    }
}

impl crate::multiaxis::LeadSteel for LeadGate<'_> {
    fn strikes(&self, path: &Toolpath) -> Option<String> {
        const STEEL: &str = "the workholding (a tagged fixture or the machine table)";
        let (turning, fixed) = self.steel;
        if !fixed.is_empty() && self.stacked() {
            return Some(format!("beside {STEEL}, fixed steel on stacked rotaries is judged along the whole program, not a lead"));
        }
        let (c, tol, kind) = self.stamp;
        let path = match super::super::rotary_gate::stamp_spindle_c(path.clone(), c, (self.machine, super::super::rotary_gate::Unwind::Radial), tol, kind) {
            Ok(p) => p,
            Err(e) => return Some(format!("the spindle's C cannot hold it: {e}")),
        };
        let wh = verify::Workholding { turning, fixed, axis: self.axis.0, a_turn_short: self.axis.1, chain: None };
        let hit = crate::fixture_struck::path_hits(&path, self.tool, &wh, self.spindle, self.meshes).into_iter().find_map(|w| match w {
            Warning::FixtureHit { fixture_part, .. } => Some(fixture_part),
            _ => None,
        })?;
        let part = match hit {
            FixturePart::Shank => "shank",
            FixturePart::Holder => "holder",
            FixturePart::Spindle => "spindle housing",
            FixturePart::Rapid => "body on a rapid",
            FixturePart::Flute => "flutes",
        };
        Some(format!("the tool's {part} would strike {STEEL}, by the post gate's own check"))
    }
}

#[cfg(test)]
#[path = "rotary_lead_gate_tests.rs"]
mod tests;
