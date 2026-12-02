//! The joint angles of a two-rotary tilt chain (#4417): which angles an
//! A rotary about X and a B rotary about Y must hold so that the tool
//! stands on the axis the stream's letters state, for the nest order
//! that the machine file gives, chosen from the angles the rotaries
//! already hold.
//!
//! Provenance: the product of rotations along a serial chain (J. J.
//! Craig, "Introduction to Robotics", ch. 2-3) and our own pose law
//! (`cl::pose`: axis = Ry(B)·Rx(A)·Z, B the outer factor). A head chain
//! puts its outer (parent) rotary on the left of the product; a table
//! chain turns the work, so the tool seen from the work takes the
//! inverse and the rotary nearest the work is on the left.
//!
//! One rule, one implementation: the machine check ([`JointTrack`]) and
//! every G43.4 post (the prelude's `chainAngles`, through the host call
//! in `post::tilt_chain`) read the same script-facing rotaries and call
//! [`Chain::solve`] with the same held state, so the check judges the
//! joint solution that the post writes.

use super::Machine;
use crate::cl::{Move, MoveKind, Toolpath};
use serde_json::Value;

pub use super::tilt_solve::{Step, CUT_TURN_MAX};

/// Below this, an angle (degrees) or a component is zero.
pub(super) const DUST: f64 = 1e-9;

/// Which letter is the outer factor of the chain's tool-axis product.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TiltNest {
    /// B is the outer factor, as in the pose law: the letters are the
    /// joint angles.
    Letters,
    /// A is the outer factor: the joint angles are solved again.
    AOuter,
    /// The file does not say which rotary carries the other.
    Unstated,
}

/// One rotary of the tilt pair, as the post script reads it
/// (`machine.rotaries`).
#[derive(Clone, Debug, PartialEq)]
pub struct Rotary {
    pub name: String,
    pub direction: [f64; 3],
    pub travel: Option<(f64, f64)>,
    pub parent: Option<String>,
    pub turns_part: Option<bool>,
    /// The control reads the word negated (`table_rh`).
    pub table_rh: bool,
}

/// The tilt pair of a machine: an A rotary about X and a B rotary about
/// Y. None when the machine does not state both.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Chain {
    pub(super) pair: Option<(Rotary, Rotary)>,
}

fn num(v: Option<&Value>) -> Option<f64> {
    v.and_then(Value::as_f64).filter(|x| x.is_finite())
}

/// The first rotary named `letter` in the script's `rotaries`, when its
/// direction lies along component `k` (0 X, 1 Y) within 0.998 of its
/// length squared - the posts' own test.
fn tilting(rotaries: &[Value], letter: &str, k: usize) -> Option<Rotary> {
    let r = rotaries
        .iter()
        .find(|r| r.get("name").and_then(Value::as_str).is_some_and(|n| n.eq_ignore_ascii_case(letter)))?;
    let d = r.get("direction").and_then(Value::as_array).filter(|d| d.len() == 3)?;
    let direction = [num(d.first())?, num(d.get(1))?, num(d.get(2))?];
    let n2 = direction.iter().map(|v| v * v).sum::<f64>();
    if !(n2 > 0.0 && direction[k] * direction[k] >= 0.998 * n2) {
        return None;
    }
    let travel = r
        .get("travel")
        .and_then(Value::as_array)
        .filter(|t| t.len() == 2)
        .and_then(|t| Some((num(t.first())?, num(t.get(1))?)));
    Some(Rotary {
        name: letter.to_owned(),
        direction,
        travel,
        parent: r.get("parent").and_then(Value::as_str).map(str::to_ascii_uppercase),
        turns_part: r.get("turnsPart").and_then(Value::as_bool),
        table_rh: r.get("signConvention").and_then(Value::as_str) == Some("table_rh"),
    })
}

impl Chain {
    /// The tilt pair of the script's `machine.rotaries` array.
    #[must_use]
    pub fn from_rotaries(rotaries: &Value) -> Self {
        let rs = rotaries.as_array().map(Vec::as_slice).unwrap_or(&[]);
        let pair = tilting(rs, "A", 0).zip(tilting(rs, "B", 1));
        Self { pair }
    }

    /// The tilt pair of `m`, read from the rotaries that a post script
    /// sees for it (`post::machine::mirror`, then `script_props`).
    #[must_use]
    pub fn of_machine(m: &Machine) -> Self {
        let props = crate::post::machine::script_props(&crate::post::machine::mirror(m));
        props.get("rotaries").map(Self::from_rotaries).unwrap_or_default()
    }

    /// True when the machine states the A-about-X and B-about-Y pair.
    #[must_use]
    pub fn has_pair(&self) -> bool {
        self.pair.is_some()
    }
}

/// The nest of the pair: see [`TiltNest`].
#[must_use]
pub fn tilt_nest(a: &Rotary, b: &Rotary) -> TiltNest {
    let b_on_a = b.parent.as_deref() == Some("A");
    let a_on_b = a.parent.as_deref() == Some("B");
    let outer_a = match (a.turns_part, b.turns_part) {
        // A head chain: the parent is the outer factor.
        (Some(false), Some(false)) if b_on_a => true,
        (Some(false), Some(false)) if a_on_b => false,
        // A table chain: the rotary nearest the work is the outer factor.
        (Some(true), Some(true)) if b_on_a => false,
        (Some(true), Some(true)) if a_on_b => true,
        // A table under a head: the table is the outer factor.
        (Some(true), Some(false)) => true,
        (Some(false), Some(true)) => false,
        _ => return TiltNest::Unstated,
    };
    if outer_a { TiltNest::AOuter } else { TiltNest::Letters }
}

/// The joint angles [A, B, C] that the machine's rotaries hold for the
/// pose-law `letters` of a lone pose (no held angles): the first
/// solution inside the travel. A machine without the pair, and a pose
/// that turns at most one of the two, keep the letters.
///
/// # Errors
/// The refusal text, shared word for word with the post prelude.
pub fn joint_angles(m: &Machine, letters: [f64; 3]) -> Result<[f64; 3], String> {
    Chain::of_machine(m).solve(letters, None, false).map(|s| s.joints)
}

/// The held state of one toolpath, as the post keeps it for a section:
/// the joints of the last leaning move. The machine check steps it over
/// each move in order.
#[derive(Clone, Debug)]
pub struct JointTrack {
    chain: Chain,
    held: Option<[f64; 2]>,
}

impl JointTrack {
    #[must_use]
    pub fn new(m: &Machine) -> Self {
        Self { chain: Chain::of_machine(m), held: None }
    }

    #[must_use]
    pub fn has_pair(&self) -> bool {
        self.chain.has_pair()
    }

    /// The joint solution of a leaning move, the one the post writes.
    /// None for a move that states no lean: no axis, an upright axis, or
    /// a C-axis live-tool move. A rapid is not a cut.
    pub fn step(&mut self, mv: &Move) -> Option<Result<Step, String>> {
        if mv.rotary.is_some() {
            return None;
        }
        let axis = mv.axis.filter(|a| !crate::cl::is_vertical(a))?;
        let letters = crate::cl::axis_to_angles(axis);
        let step = self.chain.solve(letters, self.held, mv.kind != MoveKind::Rapid);
        if let Ok(s) = &step {
            self.held = s.held;
        }
        Some(step)
    }
}

/// The joint solution that [`JointTrack`] judges for each move of `path`
/// (None where a move states no lean).
#[must_use]
pub fn path_joints(m: &Machine, path: &Toolpath) -> Vec<Option<Result<Step, String>>> {
    let mut track = JointTrack::new(m);
    path.moves.iter().map(|mv| track.step(mv)).collect()
}
