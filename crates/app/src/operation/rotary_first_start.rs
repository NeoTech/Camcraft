//! Search for a clear clearance height or first pose for [`super`] (#9914,
//! #10282). Each answer is read itself across all ways round of a table and
//! with the spindle housing, never guessed.
//!
//! Provenance: our own search over [`FirstTurnLaw`], [`FirstTurnProof`] and
//! [`Fixtures`].

use crate::cl::{Move, MoveKind};
use crate::geometry::Point3;
use crate::machine::{AxisLimits, Machine};
use crate::verify::{FirstTurn, FirstTurnLaw, FirstTurnProof};

use super::super::rotary_first_steel::{rounds, Fixtures};
use super::super::rotary_first_words::{as_written, Words};
use super::{joints_at, ways};

/// The most that the search for a clear height goes up, mm.
const MOST_RAISE: u32 = 1024;
/// The step of the search for a clear first angle, degrees.
const ANGLE_STEP: f64 = 5.0;

/// A first turn that strikes, and the search for one that is clear. Each
/// answer is read itself, not worked out.
pub(super) struct Start<'a> {
    pub(super) read: &'a FirstTurnLaw,
    pub(super) proof: Option<&'a FirstTurnProof>,
    /// The fixtures, which must be clear too.
    pub(super) steel: Option<&'a Fixtures>,
    pub(super) machine: &'a Machine,
    pub(super) turn: FirstTurn,
    pub(super) axis: [f64; 3],
    pub(super) clearance: f64,
    /// The Z of the work zero in the document.
    pub(super) zero: f64,
}

impl Start<'_> {
    pub(super) fn clear(&self, turn: &FirstTurn) -> bool {
        let each = |turn: &FirstTurn| ways(self.machine, turn);
        let work_clear = rounds(self.machine, turn).into_iter().all(|way| {
            self.proof.is_some_and(|p| p.clears(&way.turn)) || matches!(self.read.strikes(&way.turn, &each(&way.turn)), Ok(None))
        });
        work_clear && self.steel.is_none_or(|s| s.struck(self.machine, turn, &each).is_ok_and(|s| s.names.is_empty()))
    }

    /// What the user can do. No kind has a setting for its first pose
    /// (`start_exit` of `list_operation_types`): the climb flag and the order of
    /// the two edges move it in Rotary Flow (`flow`), and nothing in the others.
    pub(super) fn cure(&self, words: &Words, flow: bool) -> String {
        if let Some(z) = self.clear_height() {
            return format!("a clearance height at {} is clear on that turn", words.height(z));
        }
        let turned = "cut this side in a second setup with the part turned over";
        match self.clear_pose().map(|pose| as_written(self.machine, pose)) {
            Some([a, b]) if flow => format!("no clearance height is clear on that turn, but a first pose at A{a} B{b} is: change Climb or the order of the two edges, so that the passes start on that side, or {turned}"),
            Some([a, b]) => format!("no clearance height is clear on that turn, but a first pose at A{a} B{b} is, and this operation has no setting for it: {turned}"),
            None => format!("no clearance height is clear on that turn: {turned}"),
        }
    }

    /// The first clearance height, in whole mm, that is clear in a search that
    /// doubles its step. The start of the path can stay at its own radius or
    /// go out with the height, so the two are read.
    pub(super) fn clear_height(&self) -> Option<f64> {
        let base = self.clearance.floor();
        let reach = self.machine.axis(2).and_then(AxisLimits::program_travel).map_or(f64::INFINITY, |(lo, hi)| lo.max(hi));
        // The travel is that of the program, from the work zero (`check_path`).
        let fits = |up: &u32| base + f64::from(*up) - self.zero <= reach;
        let clear = |up: &u32| {
            let z = base + f64::from(*up);
            let out = z - self.clearance;
            let to = self.turn.to;
            let moved = Point3::new(to.x + self.axis[0] * out, to.y + self.axis[1] * out, to.z + self.axis[2] * out);
            [to, moved].iter().all(|to| self.clear(&FirstTurn { to: *to, from_z: z.max(to.z), ..self.turn }))
        };
        let ups = std::iter::successors(Some(1u32), |up| (up * 2 <= MOST_RAISE).then_some(up * 2));
        ups.take_while(fits).find(clear).map(|up| base + f64::from(up))
    }

    /// The joints of the pose nearest to the first one, turned about the work
    /// towards the upright tool, that is clear.
    pub(super) fn clear_pose(&self) -> Option<[f64; 2]> {
        let lift = |deg: f64| self.read.about(self.turn.to, self.axis, deg).1[2];
        let sense = if lift(1.0) >= lift(-1.0) { 1.0 } else { -1.0 };
        let chain = crate::machine::tilt_chain::of_machine(self.machine);
        (1..36).map(|k| f64::from(k) * ANGLE_STEP * sense).find_map(|deg| {
            let (to, axis) = self.read.about(self.turn.to, self.axis, deg);
            let mv = Move { axis: Some(axis), ..Move::new(MoveKind::Rapid, to, to, None) };
            // A pose that the rotaries cannot hold is no advice.
            let joints = joints_at(self.machine, &mv).filter(|&[a, b]| chain.travel_refusal([a, b, 0.0]).is_none())?;
            self.clear(&FirstTurn { to, from_z: self.clearance.max(to.z), joints, ..self.turn }).then_some(joints)
        })
    }
}
