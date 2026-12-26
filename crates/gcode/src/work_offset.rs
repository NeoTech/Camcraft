//! Work offsets: `G54`..`G59` and the extended offsets `G154 P<n>` (Haas) and `G54.1 P<n>` (FANUC, #9044).
//! Provenance: RS-274/NGC (NISTIR 6556) for G54..G59; the Haas mill G-code list for G154 P1 to P99; `assets/posts/haas.cps` and `doosan-puma-lathe.cps` for the offset numbers after 6 and the 300 offsets of a FANUC.

use std::fmt;

use crate::block::{DecodedBlock, Group1G, NonModalG, PathControlG};
use crate::types::GcodeError;

/// Active work offset. It prints as the word of its control: `G55`, `G154 P3` or `G54.1 P3`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum WorkOffset {
    #[default]
    G54,
    G55,
    G56,
    G57,
    G58,
    G59,
    /// `G154 P<n>`, `n` from 1 to 99 (Haas).
    G154(u16),
    /// `G54.1 P<n>`, `n` from 1 to 300 (FANUC).
    G54p1(u16),
}

/// The word that selects an extended work offset on a control.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ExtendedOffsets {
    /// No extended offset is read: `G154` and `G54.1` are refused.
    #[default]
    None,
    /// `G154 P1` to `P99` (Haas).
    G154,
    /// `G54.1 P1` to `P300` (FANUC; the count is an option of the control).
    G54p1,
}

impl ExtendedOffsets {
    /// Extended offset `n` of this control, or `None` when it has no such offset.
    #[must_use]
    pub fn offset(self, n: u16) -> Option<WorkOffset> {
        match self {
            ExtendedOffsets::G154 if (1..=99).contains(&n) => Some(WorkOffset::G154(n)),
            ExtendedOffsets::G54p1 if (1..=300).contains(&n) => Some(WorkOffset::G54p1(n)),
            _ => None,
        }
    }

    /// Whether a program of this control can select `offset`.
    #[must_use]
    pub fn has(self, offset: WorkOffset) -> bool {
        match offset {
            WorkOffset::G154(n) | WorkOffset::G54p1(n) => self.offset(n) == Some(offset),
            _ => true,
        }
    }
}

impl WorkOffset {
    /// The six offsets of every control in table order (`G54` .. `G59`).
    pub const ALL: [WorkOffset; 6] =
        [WorkOffset::G54, WorkOffset::G55, WorkOffset::G56, WorkOffset::G57, WorkOffset::G58, WorkOffset::G59];

    /// 1-based offset number: 1 for `G54` .. 6 for `G59`, then 7 for extended offset 1.
    #[must_use]
    pub const fn number(self) -> u16 {
        match self {
            WorkOffset::G54 => 1,
            WorkOffset::G55 => 2,
            WorkOffset::G56 => 3,
            WorkOffset::G57 => 4,
            WorkOffset::G58 => 5,
            WorkOffset::G59 => 6,
            WorkOffset::G154(n) | WorkOffset::G54p1(n) => n.saturating_add(6),
        }
    }

    /// 0-based index: 0 to 5 for `G54`..`G59`, from 6 for an extended offset.
    #[must_use]
    pub const fn index(self) -> usize {
        (self.number() as usize).saturating_sub(1)
    }

    /// The offset that `word` names (`G55`, `G154 P3`, `G154P3`, `G54.1 P3`), or `None`.
    #[must_use]
    pub fn from_word(word: &str) -> Option<Self> {
        let word: String = word.chars().filter(|c| !c.is_whitespace()).collect::<String>().to_ascii_uppercase();
        if let Some(plain) = Self::ALL.into_iter().find(|o| o.to_string() == word) {
            return Some(plain);
        }
        let (code, p) = word.split_once('P')?;
        let control = match code {
            "G154" => ExtendedOffsets::G154,
            "G54.1" => ExtendedOffsets::G54p1,
            _ => return None,
        };
        control.offset(p.parse().ok()?)
    }
}

impl fmt::Display for WorkOffset {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            WorkOffset::G154(n) => write!(f, "G154 P{n}"),
            WorkOffset::G54p1(n) => write!(f, "G54.1 P{n}"),
            plain => write!(f, "G{}", plain.number().saturating_add(53)),
        }
    }
}

/// Give the extended offset of a decoded block its `P` word, and take that word off the block.
///
/// `apply_g` writes the offset with number 0. `P` has one owner: a block with another code that
/// reads `P` (a dwell, `G10`, `G64` or a canned cycle), or a passive M code, which can, is refused.
pub fn take_extended_p(b: &mut DecodedBlock) -> Result<(), GcodeError> {
    let (control, code, last) = match b.work_offset {
        Some(WorkOffset::G154(_)) => (ExtendedOffsets::G154, "G154", 99),
        Some(WorkOffset::G54p1(_)) => (ExtendedOffsets::G54p1, "G54.1", 300),
        _ => return Ok(()),
    };
    let line = b.line;
    let other = matches!(b.non_modal, Some(NonModalG::Dwell | NonModalG::OffsetData))
        || b.path_control == Some(PathControlG::Continuous)
        || matches!(b.group1, Some(Group1G::Cycle(_)))
        || !b.passive_m.is_empty();
    if other {
        return Err(GcodeError::InvalidModal {
            line,
            message: format!("{code} cannot share a block with G4, G10, G64, a canned cycle or a passive M code: the P word would have two meanings"),
        });
    }
    let p = b.p.take().ok_or_else(|| GcodeError::InvalidModal {
        line,
        message: format!("{code} needs a P word (P1 to P{last})"),
    })?;
    b.p_has_point = false;
    // The cast saturates, so a value out of range stays out of the range of `offset`.
    let n = if p.fract() == 0.0 { p as u16 } else { 0 };
    let offset = control.offset(n).ok_or_else(|| GcodeError::UnsupportedCode {
        line,
        code: format!("{code} P{p}"),
        reason: format!("{code} takes P1 to P{last}"),
    })?;
    b.work_offset = Some(offset);
    Ok(())
}
