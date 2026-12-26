//! #8946: the rapid stop of a ring-to-ring dive over carried stock.
//! Provenance: our own fixtures; no vendor material.

use super::*;
use crate::approach::Approach;
use crate::links::Links;
use crate::machining2d::{Lead, Side};

const RETRACT: f64 = 27.0;
const CARRIED: f64 = 32.0;

fn params(pass: Link, material_top: Option<f64>) -> ContourParams {
    ContourParams {
        tool_diameter: 4.0,
        stock_to_leave: 0.0,
        clearance_z: 35.0,
        retract_z: RETRACT,
        top_z: 25.0,
        bottom_z: 15.0,
        stepdown: 5.0,
        feed: 800.0,
        plunge_feed: 200.0,
        climb: true,
        side: Side::Inside,
        lead: Lead::None,
        tolerance: 0.01,
        tab_count: 0,
        tab_width: 0.0,
        tab_height: 0.0,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        blend_turns: false,
        blend_radius: None,
        links: Links {
            level: Link::Retract,
            pass,
            approach: Approach { center_cutting: true, plunge_height: 0.5, material_top, ..Approach::DEFAULT },
            ..Links::PLANAR
        },
        picks: Default::default(),
        stock_footprint: None,
        stock_solid: None,
    }
}

/// The height where the feed of a dive to (10, 0, 20) starts.
fn feed_start(pass: Link, material_top: Option<f64>, cap: Option<f64>) -> f64 {
    let mut b = PathBuilder::new(Point3::new(0.0, 0.0, 20.0));
    ring_dive(&mut b, &params(pass, material_top), Point2::new(10.0, 0.0), 20.0, RETRACT, None, cap);
    let last = b.moves().last().expect("a dive");
    assert_eq!((last.kind, last.to.z), (MoveKind::Plunge, 20.0));
    last.from.z
}

/// The closed-ring stop and the stop of a clipped wall dive (its own cap)
/// both keep the plunge height over stock that stands over the retract
/// plane; with no such stock both stay under that plane, as before.
#[test]
fn a_ring_dive_keeps_its_plunge_height_over_carried_stock() {
    for pass in [Link::Retract, Link::Clearance] {
        for cap in [None, Some(CARRIED)] {
            let z = feed_start(pass, Some(CARRIED), cap);
            assert!((z - (CARRIED + 0.5)).abs() < 1e-9, "{pass:?}, cap {cap:?}: the feed starts at Z {z:.3}");
        }
        for (top, cap) in [(None, None), (None, Some(25.0)), (Some(26.0), Some(26.0))] {
            let z = feed_start(pass, top, cap);
            let want = top.or(cap).unwrap_or(25.0) + 0.5;
            assert!((z - want).abs() < 1e-9, "{pass:?}, stock {top:?}, cap {cap:?}: the feed starts at Z {z:.3}");
        }
    }
}
