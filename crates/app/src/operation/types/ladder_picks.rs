//! The `picks` value of Face, Trace, Engrave and Trochoidal Slot (#2832):
//! the start and exit picks every cutting kind has, plus the depth
//! ladder's mode, which these four kinds have no `links` object to hold.
//!
//! Why here and not a field of its own: each literal of the four variants
//! already fills `picks` with `Default::default()`, so a new literal on
//! any branch builds with the remainder ladder and never names the mode
//! (`docs/decisions/2832-equal-steps-four-ops.md`). The mode is read only
//! through `OpParams::equal_steps`.
//!
//! Provenance: our own parameter model (#2012's equal-steps ladder); no
//! vendor material.

use crate::path_picks::PathPicks;

/// The start and exit picks of a kind with a depth ladder and no links,
/// and that ladder's mode. Derefs to the picks, so every pick reader
/// reads it as the `PathPicks` of any other kind.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LadderPicks {
    /// The user's start and exit picks (#1448).
    pub path: PathPicks,
    /// The equal-steps depth ladder (#2012, #2832): `false` (the default)
    /// is the remainder ladder every earlier file holds.
    pub equal_steps: bool,
}

impl From<PathPicks> for LadderPicks {
    fn from(path: PathPicks) -> Self {
        Self { path, equal_steps: false }
    }
}

impl std::ops::Deref for LadderPicks {
    type Target = PathPicks;
    fn deref(&self) -> &PathPicks {
        &self.path
    }
}

impl std::ops::DerefMut for LadderPicks {
    fn deref_mut(&mut self) -> &mut PathPicks {
        &mut self.path
    }
}

/// The start and exit picks, depth-ladder mode (#2832), and pass options
/// (#9902) of a [`super::OpParams::Face`] operation.
///
/// Derefs to [`PathPicks`] so every pick reader sees it identically to any
/// other operation's picks, while existing `OpParams::Face` literals on any
/// branch keep building with `picks: Default::default()`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FacePicks {
    /// The user's start and exit picks (#1448).
    pub path: PathPicks,
    /// The equal-steps depth ladder (#2012, #2832): `false` (the default)
    /// is the remainder ladder every earlier file holds.
    pub equal_steps: bool,
    /// Unidirectional passes (#9902): every row runs in the same direction,
    /// lifting to clearance between rows instead of reversing.
    pub one_way: bool,
    /// Pass direction in degrees counterclockwise from work coordinate +X (#9902),
    /// in `[0, 360)`. `0.0` runs passes along +X/-X (the legacy default).
    pub direction_angle: f64,
    /// Extra distance (mm, >= 0) the outer rows run past the low and high
    /// cross-pass edges along the stepover axis (#9902).
    pub stepover_overrun: f64,
}

impl From<PathPicks> for FacePicks {
    fn from(path: PathPicks) -> Self {
        Self { path, ..Self::default() }
    }
}

impl From<LadderPicks> for FacePicks {
    fn from(l: LadderPicks) -> Self {
        Self { path: l.path, equal_steps: l.equal_steps, ..Self::default() }
    }
}

impl std::ops::Deref for FacePicks {
    type Target = PathPicks;
    fn deref(&self) -> &PathPicks {
        &self.path
    }
}

impl std::ops::DerefMut for FacePicks {
    fn deref_mut(&mut self) -> &mut PathPicks {
        &mut self.path
    }
}
