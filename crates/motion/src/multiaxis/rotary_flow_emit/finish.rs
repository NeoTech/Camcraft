//! The finish of the Rotary Flow emitter: the program handed back with
//! the kernel's notes, refused when no move survived or a move left the
//! finite horizon.
//!
//! Provenance: moved without a change of behaviour from
//! `rotary_flow_emit.rs` (#6461), to keep that file under 400 lines
//! once #6356 merged; our own code.

use crate::cl::{MoveKind, PathBuilder, Toolpath};
use crate::machining2d::GenError;

use super::Emitter;

impl Emitter<'_> {
    /// #8079: the moves `run` writes from where the tool stands, in the
    /// pose it holds, on a program of their own - this one is untouched.
    /// It opens on a move of no length that states the held pose.
    pub(in crate::multiaxis) fn trial(&self, run: impl FnOnce(&mut Self) -> Result<(), GenError>) -> Result<Toolpath, GenError> {
        let at = self.builder.as_ref().map(PathBuilder::at).ok_or_else(|| GenError::Invalid(format!("{}: the emitter was not opened", self.kind)))?;
        let mut b = PathBuilder::new(at);
        b.set_axis(self.held);
        b.push(MoveKind::Rapid, at, None);
        let mut one = Emitter { builder: Some(b), ..*self };
        run(&mut one)?;
        one.finish(Vec::new())
    }

    /// The moves written so far (#7574: the ladder's trace reads which
    /// moves a pass wrote).
    pub(in crate::multiaxis) fn count(&self) -> usize {
        self.builder.as_ref().map_or(0, |b| b.moves_len())
    }

    /// The finished program; `notes` ride the path to the status
    /// line, the kernel's own statements of what it did.
    pub(in crate::multiaxis) fn finish(mut self, notes: Vec<String>) -> Result<Toolpath, GenError> {
        let kind = self.kind;
        let none = || {
            GenError::Empty(format!(
                "{kind} planned no moves - no band survived the picks"
            ))
        };
        let b = self.builder.take().ok_or_else(none)?;
        let mut out = b.finish();
        if out.moves.is_empty() {
            return Err(none());
        }
        if !out.all_finite() {
            return Err(GenError::Invalid(format!(
                "a {kind} path left the finite horizon"
            )));
        }
        out.notes = notes;
        Ok(out)
    }
}
