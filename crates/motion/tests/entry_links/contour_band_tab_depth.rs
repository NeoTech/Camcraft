//! #8995: a whole-model 2D Contour with two depth bands and tabs that are
//! higher than the band boundary cuts no deeper than one stepdown: no lead
//! stands in the stock that the first band left, and no cut of the second
//! band goes through a tab of the first one.
//!
//! Provenance: our own meshes and axial engagement check; no vendor material
//! consulted.
//!
//! Gate map: covers camcraft_motion::machining2d (tab_above, tab_band, tab_leads, contour, contour_avoid_emit, contour_avoid_whole).

use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::entry::Entry3D;
use camcraft_motion::links::Link;
use camcraft_motion::machining2d::{ContourParams, Lead, TAB_LEAD_IN, TAB_LEAD_OUT};

use super::contour_band_order_ridge::{assert_safe, params, paths};

const ARC: Lead = Lead::Arc { radius: 4.0 };
const LINE: Lead = Lead::Linear { length: 6.0 };

/// The contour of the issue: the band boundary at Z 10 stands under a tab
/// top at Z 12 (`tab_height`).
fn tabbed(lead: Lead, tab_height: f64) -> ContourParams {
    ContourParams { lead, tab_count: 2, tab_width: 5.0, tab_height, ..params(0.0, Link::Retract, None) }
}

/// The length of the feeds around the tower at height `z`.
fn cut_at(t: &Toolpath, tower_x: f64, z: f64) -> f64 {
    t.moves
        .windows(2)
        .filter(|w| w[1].kind != MoveKind::Rapid && (w[1].to.z - z).abs() < 1e-9 && (w[0].to.z - z).abs() < 1e-9)
        .filter(|w| (w[1].to.x - tower_x).abs() < 25.0)
        .map(|w| (w[1].to.x - w[0].to.x).hypot(w[1].to.y - w[0].to.y))
        .sum()
}

/// The table of the issue: 20.000 mm with the arc, 7.000 mm with the line
/// and with no lead, at a stepdown of 5 mm. The tower is still cut to the
/// bottom beside its tabs.
#[test]
fn a_second_band_under_the_tab_top_cuts_one_stepdown() {
    for tower_x in [-50.0, -70.0] {
        for lead in [ARC, LINE, Lead::None] {
            for (word, t) in paths(tower_x, 0.0, &tabbed(lead, 12.0)) {
                let label = format!("{word} tower X{tower_x} {lead:?}");
                assert_safe(&label, &t);
                // The two bands leave the same two tabs: about 108 mm of ring,
                // less two windows of the tab width and the tool (15 mm).
                for z in [10.0, 5.0, 0.0] {
                    let cut = cut_at(&t, tower_x, z);
                    assert!((60.0..80.0).contains(&cut), "{label}: the tower is cut {cut:.3} mm long at Z{z}; notes {:?}", t.notes);
                }
            }
        }
    }
}

/// The leads that the second band drops are named.
#[test]
fn the_dropped_leads_of_a_second_band_are_named() {
    for (word, t) in paths(-50.0, 0.0, &tabbed(ARC, 12.0)) {
        for note in [TAB_LEAD_IN, TAB_LEAD_OUT] {
            assert!(t.notes.iter().any(|n| n == note), "{word}: {:?}", t.notes);
        }
    }
}

/// The sweep of the issue: 4 distances, 4 transitions, 2 lead-in heights,
/// 2 pass links, each with the leads and with none.
fn sweep(lead: Lead) {
    for tower_x in [-45.0, -50.0, -60.0, -70.0] {
        for transition in [None, Some(Entry3D::Plunge), Some(Entry3D::Arc), Some(Entry3D::Ramp)] {
            for height in [0.0, 4.0] {
                for pass in [Link::Retract, Link::KeepDown] {
                    let p = ContourParams { links: params(height, pass, transition).links, ..tabbed(lead, 12.0) };
                    for (word, t) in paths(tower_x, 0.0, &p) {
                        assert_safe(&format!("{word} X{tower_x} {lead:?} {transition:?} height {height} {pass:?}"), &t);
                    }
                }
            }
        }
    }
}

#[test]
fn no_arc_lead_of_the_sweep_is_deeper_than_one_stepdown() {
    sweep(ARC);
}

#[test]
fn no_linear_lead_of_the_sweep_is_deeper_than_one_stepdown() {
    sweep(LINE);
}

#[test]
fn no_cut_of_the_sweep_without_a_lead_is_deeper_than_one_stepdown() {
    sweep(Lead::None);
}

/// Tab tops on, over and under the levels around the boundary, more tabs,
/// wider tabs, and the other direction.
#[test]
fn no_tab_top_or_tab_count_lets_a_second_band_cut_deeper() {
    for tab_height in [6.0, 10.0, 10.5, 15.0, 18.0, 24.0] {
        for (tab_count, tab_width) in [(1, 5.0), (3, 2.0), (4, 8.0)] {
            for climb in [true, false] {
                for lead in [ARC, Lead::None] {
                    let p = ContourParams { tab_count, tab_width, climb, ..tabbed(lead, tab_height) };
                    for (word, t) in paths(-50.0, 0.0, &p) {
                        assert_safe(&format!("{word} height {tab_height} {tab_count} x {tab_width} climb {climb} {lead:?}"), &t);
                    }
                }
            }
        }
    }
}
