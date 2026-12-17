//! A spindle speed change inside one operation (#6684): the 3D Finish
//! boundary pass runs at its own rpm, and the raster lines after it at
//! the tool's. Provenance: RS-274 / ISO 6983 S word (spindle speed) and
//! the general control practice of a dwell where the control does not
//! wait for the new speed; our own record. No vendor material consulted.

use crate::geometry::Point3;

use super::moves::Move;

/// The spindle runs at `rpm` from move `at` on: the post writes the S
/// word before that move. `rpm` `None` is back to the operation's own
/// speed - the section's S, which the post resolves when it writes, so a
/// later edit of the tool's speed cannot leave a stale number here.
/// `from` is the witness: the start point of
/// move `at` when the change was made. A transform that moves the
/// path's moves must carry the witness with them; a change whose witness
/// no longer sits on its move is not trusted, and the post refuses the
/// operation by name instead of writing the S word at a wrong move.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpindleChange {
    pub at: usize,
    pub rpm: Option<f64>,
    pub from: Point3,
}

/// The witness tolerance, mm: a transform's rounding, never a move.
const WITNESS_TOL: f64 = 1e-6;

impl SpindleChange {
    /// A change before `moves[at]`, its witness taken from the move.
    /// `None` when there is no such move or a stated rpm is not a
    /// finite positive speed.
    #[must_use]
    pub fn before(moves: &[Move], at: usize, rpm: Option<f64>) -> Option<Self> {
        let m = moves.get(at)?;
        let c = SpindleChange { at, rpm, from: m.from };
        c.is_sane(moves).then_some(c)
    }

    /// Does the change sit on its move, at a finite positive rpm (or the
    /// operation's own)?
    #[must_use]
    pub fn is_sane(&self, moves: &[Move]) -> bool {
        let Some(m) = moves.get(self.at) else {
            return false;
        };
        self.rpm.is_none_or(|r| r.is_finite() && r > 0.0)
            && self.from.x.is_finite()
            && self.from.y.is_finite()
            && self.from.z.is_finite()
            && (m.from.x - self.from.x).abs() <= WITNESS_TOL
            && (m.from.y - self.from.y).abs() <= WITNESS_TOL
            && (m.from.z - self.from.z).abs() <= WITNESS_TOL
    }

    /// The change moved with its path: the move index shifted by
    /// `shift` and the witness mapped by `map`.
    #[must_use]
    pub fn mapped(&self, shift: usize, map: impl Fn(Point3) -> Point3) -> Self {
        SpindleChange { at: self.at + shift, rpm: self.rpm, from: map(self.from) }
    }
}

/// Are all the changes of a path sane and in move order?
#[must_use]
pub fn all_sane(changes: &[SpindleChange], moves: &[Move]) -> bool {
    changes.iter().all(|c| c.is_sane(moves)) && changes.windows(2).all(|w| w[0].at < w[1].at)
}

/// The changes carried through a move-for-move map (`new[i]` is `old[i]`
/// moved): each change sane on `old` takes its witness from `new` at the
/// same index. A change not sane on `old`, or past the end of `new`, is
/// kept as it was, so the post still refuses it by name.
#[must_use]
pub fn carried(changes: &[SpindleChange], old: &[Move], new: &[Move]) -> Vec<SpindleChange> {
    changes
        .iter()
        .map(|c| match new.get(c.at) {
            Some(m) if c.is_sane(old) => SpindleChange { from: m.from, ..*c },
            _ => *c,
        })
        .collect()
}
