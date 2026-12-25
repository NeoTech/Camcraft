//! The feed height of an entry (#8782): the caller's proof of the column
//! under each entry, and the height down to which the converter may go in
//! rapid. Without the proof, or where it does not hold, the descent is fed
//! from the clearance height as before.
//! Provenance: our own design (`docs/decisions/8782-proved-feed-height.md`);
//! the rapid-to-feed-height-then-feed descent of general machining practice.

use super::{EmitRefusal, pen::EMIT_TOL};
use crate::geo2d::Point2;
use crate::geometry::Point3;

/// Refusal reason: a feed gap that is not a positive finite number.
pub const BAD_FEED_GAP: &str = "the feed height needs a positive finite gap above the proved floor of the column";
/// Refusal reason: a cutter radius that is not a positive finite number.
pub const BAD_FOOTPRINT: &str = "the feed height needs the positive finite cutter radius that the floor of the column is read over";
/// Refusal reason: a proved floor above the height the tool comes in at.
pub const COLUMN_BLOCKED: &str =
    "the proved floor of an entry's column is above the height the tool comes in at: the column is blocked, and the rapid over it would touch";

/// The proof of the columns under the entries, given by the caller.
///
/// `floor_at(xy, r)` is the lowest setup Z that the tool tip may reach on
/// the straight way down over `xy` with no part of the tool touching the
/// stock that is left after the earlier operations, a jaw or a clamp. It
/// is read over the whole tool, never at the point `xy` alone:
/// - the cutter: the highest obstacle anywhere under the disc of radius
///   `r` (the cutter radius given to [`FreeColumns::new`]) round `xy`, the
///   maximum over the disc, not the value at its centre. `r` must be the
///   full radius of the tool that the plan was built for: the converter
///   cannot check it (the entry does not keep its tool), and a smaller
///   radius is a wrong proof;
/// - the shank and the holder: the highest obstacle under each one's own
///   (wider) disc round `xy`, lowered by its height above the tool tip.
///
/// The floor is the highest of these. `None`, or a floor that is not a
/// finite number, means "not proved" for that column. A floor above the
/// height the tool comes in at (the clearance height, or the exit height of
/// the level before when that is higher) says that the column is blocked:
/// the entry is refused by name ([`COLUMN_BLOCKED`]). Over a proved column
/// the rapid ends `gap` above the floor, never under the first point of the
/// entry nor under the stock top; the rest of the way down, the approach
/// included, is fed.
pub struct FreeColumns<'a> {
    floor_at: &'a dyn Fn(Point2, f64) -> Option<f64>,
    radius: f64,
    gap: f64,
}

impl<'a> FreeColumns<'a> {
    /// The proof with the cutter radius `radius` that `floor_at` reads
    /// over, and the gap of the feed height above the floor.
    pub fn new(floor_at: &'a dyn Fn(Point2, f64) -> Option<f64>, radius: f64, gap: f64) -> Result<Self, EmitRefusal> {
        if !(radius.is_finite() && radius > 0.0) {
            return Err(EmitRefusal::new(BAD_FOOTPRINT));
        }
        if !(gap.is_finite() && gap > 0.0) {
            return Err(EmitRefusal::new(BAD_FEED_GAP));
        }
        Ok(Self { floor_at, radius, gap })
    }

    #[must_use]
    pub fn gap(&self) -> f64 {
        self.gap
    }

    #[must_use]
    pub fn radius(&self) -> f64 {
        self.radius
    }

    /// The column under the entry's first point `first`, with the tool at
    /// `at` straight over it and the stock top at `top`. Not proved: `None`.
    /// Proved: `Some(stop)`, where `stop` is where the rapid down ends
    /// (`gap` above the floor, never under `first` nor under `top`), or
    /// `None` when that is not under `at`; the rest is fed. A floor above
    /// `at` is refused by name.
    pub(super) fn column(&self, at: Point3, first: Point3, top: f64) -> Result<Option<Option<f64>>, EmitRefusal> {
        let Some(floor) = (self.floor_at)(Point2::new(first.x, first.y), self.radius).filter(|f| f.is_finite()) else {
            return Ok(None);
        };
        if floor > at.z {
            return Err(EmitRefusal::new(COLUMN_BLOCKED));
        }
        let z = (floor + self.gap).max(first.z).max(top);
        Ok(Some((z.is_finite() && z < at.z - EMIT_TOL).then_some(z)))
    }
}
