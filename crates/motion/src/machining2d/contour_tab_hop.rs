//! Tab-to-tab hop clearance and dive (#3685, #3678), split out of
//! `contour_link` to keep `contour_link.rs` within the 400-line law.
//!
//! Provenance: our own multi-depth tab-window transition law; no vendor
//! material consulted.

use crate::cl::{MoveKind, PathBuilder};
use crate::geo2d::Point2;
use crate::geometry::Point3;
use crate::links::FeedStart;

use super::axial_entry::plunge_contour;
use super::contour::ContourParams;
use super::contour_link::guard;

/// Clearance above a tab's top for a tab-to-tab hop (#3685).
pub const TAB_HOP_CLEARANCE: f64 = 1.0;

/// Tab-hop height for a tabbed level: `tab_top + TAB_HOP_CLEARANCE`, capped
/// at the level's `hop_z` so a tab near the top never rises above clearance (#3685).
#[must_use]
fn tab_hop_z(p: &ContourParams, hop_z: f64) -> f64 {
    (p.bottom_z + p.tab_height + TAB_HOP_CLEARANCE).min(hop_z)
}

/// True when `uncut` is present, `feed_start` is `Auto` (explicit `FeedStart`
/// governs the dive and repeat pecks), and the cutter disc stays over cleared
/// kerf (`disc_floor <= low_hop + 1e-6`) across the entire rapid chord
/// `from -> to` (including corner-spanning chords).
fn chord_clear_at_low_hop(b: &PathBuilder, p: &ContourParams, from: Point2, to: Point2, low_hop: f64, uncut: Option<f64>) -> bool {
    if p.links.approach.feed_start != FeedStart::Auto {
        return false;
    }
    let Some(u) = uncut else {
        return false;
    };
    let r = p.tool_diameter * 0.5;
    [0.125, 0.25, 0.375, 0.5, 0.625, 0.75, 0.875, 1.0].into_iter().all(|t| {
        let pt = Point2::new(from.x + (to.x - from.x) * t, from.y + (to.y - from.y) * t);
        super::contour_peck::disc_floor(b.moves(), pt, r, u) <= low_hop + 1e-6
    })
}

/// Tab window to tab window: up over the tab, across, down (pecked where
/// the dive would go deep under the disc, #3678: `uncut` is
/// `contour_peck::uncut_floor`).
pub(super) fn tab_window_dive(b: &mut PathBuilder, p: &ContourParams, e2: Point2, hop_z: f64, lead_top: f64, uncut: Option<f64>) {
    let low_hop = tab_hop_z(p, hop_z);
    let cur = b.at();
    let from = Point2::new(cur.x, cur.y);
    let hop_z = if chord_clear_at_low_hop(b, p, from, e2, low_hop, uncut) { low_hop } else { hop_z };
    b.push(MoveKind::Feed, Point3::new(cur.x, cur.y, hop_z), Some(p.feed));
    b.push(MoveKind::Rapid, Point3::new(e2.x, e2.y, hop_z), None);
    guard(b, p, e2, lead_top, p.entry_top(), "the dive past a tab");
    let pf = p.plunge_feed;
    super::contour_peck::dive(b, p, e2, lead_top, uncut, hop_z, pf, |b, d| plunge_contour(b, p, e2, d, pf));
}
