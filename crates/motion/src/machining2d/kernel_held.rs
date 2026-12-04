//! The held level of a kernel 2D Pocket (#4715): a level that a stage did
//! not plan as asked (a named gap, #3933: a break of the offset spiral)
//! keeps its plan. One note names the gap (place, reason, Z level), and
//! the operation warning that reads it holds the post until the user
//! changes the operation. Provenance: our own rule, from the maintainer's
//! decision on #3933 ("incomplete", not a status note and not a refusal)
//! and the Prime Directive; no vendor material consulted.

use crate::cl::{MoveKind, Toolpath};
use crate::verify::{IncompleteCause, Warning};
use camcraft_pathkernel::load::SPIRAL_BREAK;

use super::kernel_pocket::KERNEL_POCKET_NOT_AS_ASKED;

/// The note of a held level: `gaps` named gaps on the level `z`, the first
/// at (`x`, `y`), with the stage's reason `why`.
#[must_use]
pub fn held_note(gaps: usize, x: f64, y: f64, why: &str, z: f64) -> String {
    format!("{KERNEL_POCKET_NOT_AS_ASKED} ({gaps} gap(s), one at ({x:.3}, {y:.3})): {why} at Z {z:.3}")
}

/// The parts of a [`held_note`]: the gap count, the place, the reason and
/// the Z level. `None` for each other note.
#[must_use]
pub fn read_held(note: &str) -> Option<(usize, f64, f64, &str, f64)> {
    let rest = note.strip_prefix(KERNEL_POCKET_NOT_AS_ASKED)?.strip_prefix(" (")?;
    let (gaps, rest) = rest.split_once(" gap(s), one at (")?;
    let (x, rest) = rest.split_once(", ")?;
    let (y, rest) = rest.split_once(")): ")?;
    let (why, z) = rest.rsplit_once(" at Z ")?;
    let num = |s: &str| s.trim().parse::<f64>().ok().filter(|v| v.is_finite());
    Some((gaps.parse().ok()?, num(x)?, num(y)?, why, num(z)?))
}

/// The warning of the first held level of `path`, from the first cut:
/// `None` when no level is held. It holds the post (`blocks_post`).
#[must_use]
pub fn plan_incomplete_warning(path: &Toolpath) -> Option<Warning> {
    let (gaps, x_mm, y_mm, why, z_mm) = path.notes.iter().find_map(|n| read_held(n))?;
    let at = path.moves.iter().position(|m| m.kind != MoveKind::Rapid).unwrap_or(0);
    let cause = if why == SPIRAL_BREAK { IncompleteCause::SpiralBreak } else { IncompleteCause::NotAsAsked };
    Some(Warning::PlanIncomplete { at, gaps: gaps.max(1), x_mm, y_mm, z_mm, cause })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_held_note_reads_back_its_place_reason_and_level() {
        let n = held_note(2, 35.499, -4.5, SPIRAL_BREAK, -2.0);
        assert_eq!(read_held(&n), Some((2, 35.499, -4.5, SPIRAL_BREAK, -2.0)));
        assert_eq!(read_held("planner: the path kernel planned this 2D Pocket (CAMCRAFT_PLANNER=new)"), None);
    }

    #[test]
    fn a_path_without_a_held_note_has_no_warning() {
        let mut path = Toolpath::default();
        assert_eq!(plan_incomplete_warning(&path), None);
        path.notes.push(held_note(1, 1.0, 2.0, SPIRAL_BREAK, -3.0));
        let w = plan_incomplete_warning(&path);
        assert_eq!(w, Some(Warning::PlanIncomplete { at: 0, gaps: 1, x_mm: 1.0, y_mm: 2.0, z_mm: -3.0, cause: IncompleteCause::SpiralBreak }));
        assert!(w.is_some_and(|w| w.blocks_post()));
    }
}
