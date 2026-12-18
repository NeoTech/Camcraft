//! The part-off cut that a Transfer operation owns (#4599 part b3): the cut numbers of a Part
//! operation, without its bar-feeder signals and its probe ask. The transfer generates this cut
//! with the Part law, so the receiving spindle grips the part before the cut and withdraws after
//! it, in one operation that an edit cannot reorder or split.
//!
//! Provenance: our own domain model (docs/decisions/4599-sub-spindle.md 4.3, revision 3); the
//! numbers are those of `OpParams::Part`. No vendor material consulted.

use super::height::Height;
use super::params::OpParams;

/// The parting numbers of the cut: the same names and units as `OpParams::Part` (mm, mm/min).
#[derive(Clone, Debug, PartialEq)]
pub struct PartOffCut {
    pub tolerance: f64,
    pub clearance_z: Height,
    pub top_z: Height,
    /// The parting plane: the end face of the finished part.
    pub bottom_z: Height,
    pub stepdown: f64,
    pub feed: f64,
    pub plunge_feed: f64,
    /// The piece kept and the back stock (#3469).
    pub kerf: crate::turning::PartKerf,
    pub picks: crate::path_picks::PathPicks,
}

impl PartOffCut {
    /// The Part parameters this cut generates as: the same numbers, and every signal off (no
    /// bar load, a bar advance of 0, no unload, no legacy transfer flag, no probe ask).
    #[must_use]
    pub fn part_params(&self) -> OpParams {
        OpParams::Part {
            tolerance: self.tolerance,
            clearance_z: self.clearance_z,
            top_z: self.top_z,
            bottom_z: self.bottom_z,
            stepdown: self.stepdown,
            feed: self.feed,
            plunge_feed: self.plunge_feed,
            bar_load: false,
            bar_advance: 0.0,
            bar_unload: false,
            bar_transfer: false,
            inspect_tol: 0.0,
            kerf: self.kerf,
            picks: self.picks.clone(),
        }
    }

    /// The cut numbers of a Part operation; `None` for every other kind. The signals and the
    /// probe ask are not part of the cut, so they are dropped.
    #[must_use]
    pub fn from_part(params: &OpParams) -> Option<Self> {
        let OpParams::Part { tolerance, clearance_z, top_z, bottom_z, stepdown, feed, plunge_feed, kerf, picks, .. } = params
        else {
            return None;
        };
        Some(Self {
            tolerance: *tolerance,
            clearance_z: *clearance_z,
            top_z: *top_z,
            bottom_z: *bottom_z,
            stepdown: *stepdown,
            feed: *feed,
            plunge_feed: *plunge_feed,
            kerf: *kerf,
            picks: picks.clone(),
        })
    }

    /// The cut a new part-off starts from: the numbers of the Part kind's own seed.
    #[must_use]
    pub fn seed() -> Option<Self> {
        Self::from_part(&crate::operation::seed_params(super::sel::OpType::Part.ordinal()))
    }
}
