//! The Drill operation's chip-break retract at command creation (#9295):
//! `OpParams::Drill::chip_break` holds the Peck cycle's stated numbers
//! ([`crate::cl::ChipBreak`]). None stated is every older document: the
//! hole posts as the control's own chip-break cycle. A stated retract is the
//! hop of the chain, and the hole is posted as plain moves. A value that
//! makes no chain is refused by name when a command is made.
//!
//! Provenance: our own validate-early law (AGENTS.md Prime Directive) over
//! the chip-break peck of the public RS-274 vocabulary (G73).

pub(crate) mod opening_room;

use crate::drilling::CycleChoice;
use crate::machine::Kind;
use crate::operation::types::params::OpParams;
use crate::units::Unit;

/// Why a lathe takes no stated retract: no lathe post is audited to write an
/// axial drill as a chain of plain moves.
const ON_A_LATHE: &str =
    "a chip-break retract is for the mill's Z holes: the setup's machine is a lathe, whose axial drill is not posted as a chain of plain moves - clear it";

/// The door at the post for a cached `path` on a machine of `kind`: the refusal
/// of a path that holds a stated retract on a lathe, or `None`. The commands and
/// the generator refuse it, but a path that was made on a mill keeps its state
/// when the machine is changed to a lathe after it.
pub(crate) fn path_refusal(path: &crate::cl::Toolpath, kind: Kind) -> Option<String> {
    (kind == Kind::Lathe && path.cycles.iter().any(|c| c.chip_break.stated())).then(|| format!("{ON_A_LATHE}, and generate the operation again"))
}

impl OpParams {
    /// The by-name refusal of a stated retract that stands where no chain
    /// reads it: on a cycle other than Peck or Auto, or beside radial
    /// (cross) holes, whose chain makes its own fixed hop. `None` when no
    /// retract is stated. Asked by the commands and by the generator: a
    /// stored value that a command would have refused (a hand-edited file)
    /// must not ride along unread.
    fn chip_break_place_refusal(&self) -> Option<String> {
        let OpParams::Drill { cycle, cross, chip_break, .. } = self else {
            return None;
        };
        if !chip_break.stated() {
            return None;
        }
        if !matches!(cycle, CycleChoice::Peck | CycleChoice::Auto) {
            return Some("a chip-break retract needs cycle Peck or Auto: clear it before changing the cycle".into());
        }
        if !cross.is_empty() {
            return Some("a chip-break retract is for the mill's Z holes, not for radial (cross) holes: clear it".into());
        }
        None
    }

    /// The by-name refusal of a Drill operation whose stated chip-break
    /// retract cannot be used, or `None`. The commands ask it. A retract
    /// that is too long for one hole is the generator's refusal, at that
    /// hole: the hole's bottom may be unknown here.
    #[must_use]
    pub fn chip_break_refusal(&self, unit: Unit) -> Option<String> {
        let OpParams::Drill { chip_break, .. } = self else {
            return None;
        };
        self.chip_break_place_refusal().or_else(|| chip_break.refusal_in(unit))
    }

    /// The by-name refusal of a stated retract that the operation's place
    /// cannot use, whatever its value: the cycle and the cross holes (as
    /// the commands refuse them), and a lathe, whose axial drill is the
    /// turret's and which no lathe post is audited to write as a chain of
    /// plain moves. `None` when no retract is stated. The commands ask it,
    /// and the generator asks it again for a stored operation.
    #[must_use]
    pub fn chip_break_machine_refusal(&self, kind: Kind) -> Option<String> {
        let OpParams::Drill { chip_break, .. } = self else {
            return None;
        };
        self.chip_break_place_refusal().or_else(|| (chip_break.stated() && kind == Kind::Lathe).then(|| ON_A_LATHE.into()))
    }
}
