//! The staging and approach heights of the facer (#6549): when a stepdown
//! with no Top Z stages from the stock top, and where the plunge to a
//! level stops being a rapid. Provenance: the usual facing practice of
//! public machining handbooks (stepped depth cuts, rapid to a feed
//! height over the material); our own model.

use super::face::FaceParams;
use crate::cl::{MoveKind, PathBuilder};
use crate::geometry::Point3;

/// Stock stands over the face by more than one stepdown, so a stepdown
/// with no Top Z stages from the stock top (#6549). A stock top at or
/// under the face, or an unknown one, keeps the one level.
pub(super) fn auto_staged(p: &FaceParams, stepdown: f64) -> bool {
    stepdown > 0.0 && p.stock_top.is_some_and(|t| t.is_finite() && t - p.cut_z > stepdown)
}

/// Where the plunge to level `z` stops being a rapid (#6549): the plunge
/// height over the material the tool meets. That is the level above when
/// it was cut (no keep-out can have spared a column of it), else the
/// stock top; with neither known, the clearance plane - the whole drop
/// at plunge feed, as before. Never above the clearance plane.
pub(super) fn feed_stop(p: &FaceParams, z: f64, above: Option<f64>) -> f64 {
    let mat = match (above, p.stock_top) {
        (Some(a), Some(t)) => a.min(t),
        (Some(a), None) => a,
        (None, Some(t)) => t,
        (None, None) => return p.clearance_z,
    };
    if !mat.is_finite() {
        return p.clearance_z;
    }
    (mat.max(z) + crate::approach::DEFAULT_PLUNGE_HEIGHT).min(p.clearance_z)
}

/// The facer's link from where the path stands to `to` on the cut
/// level: up to the clearance plane, across at it, and down at the
/// plunge feed - the level-to-level lift, used across a bridged hole.
/// The rapid down stops at `stop` (the feed height) when that is under
/// the clearance plane (#6549).
pub(super) fn link(b: &mut PathBuilder, to: Point3, p: &FaceParams, stop: f64) {
    let at = b.at();
    b.push(MoveKind::Rapid, Point3::new(at.x, at.y, p.clearance_z), None);
    b.push(MoveKind::Rapid, Point3::new(to.x, to.y, p.clearance_z), None);
    drop_to(b, to, p, stop);
}

/// The descent onto `to`: a rapid to `stop` when that is under the
/// clearance plane, then the plunge at plunge feed.
pub(super) fn drop_to(b: &mut PathBuilder, to: Point3, p: &FaceParams, stop: f64) {
    if stop < p.clearance_z {
        b.push(MoveKind::Rapid, Point3::new(to.x, to.y, stop), None);
    }
    b.push(MoveKind::Plunge, to, Some(p.plunge_feed));
}

