//! Unit tests for wear-compensation straight+arc lead laws (#9911):
//! micro-tool radius cap, arc radius floor, sub-min formatting, post-room
//! straight/arc checks, planar walk check, and uncompensated G40 wall stand.
//! Provenance: synthetic 2D geometry fixtures.

use super::*;
use crate::entry::Entry3D;
use crate::geo2d::Loop;
use crate::geometry::Point3;
use crate::links::{Approach, Compensation, Links};

fn wear_params(diam: f64, side: Side, radius: f64, ext: f64) -> ContourParams {
    ContourParams {
        tool_diameter: diam,
        stock_to_leave: 0.0,
        clearance_z: 5.0,
        retract_z: 2.0,
        top_z: 0.0,
        bottom_z: -2.0,
        stepdown: 2.0,
        feed: 500.0,
        plunge_feed: 100.0,
        climb: true,
        side,
        lead: Lead::Arc { radius },
        tolerance: 0.01,
        tab_count: 0,
        tab_width: 0.0,
        tab_height: 0.0,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        blend_turns: false,
        blend_radius: None,
        links: Links {
            approach: Approach { compensation: Compensation::Wear, ext_in: ext, ext_out: ext, ..Approach::DEFAULT },
            ..Links::PLANAR
        },
        picks: Default::default(),
        stock_footprint: None,
        stock_solid: None,
    }
}

fn circle_region(r: f64) -> Region {
    let pts = (0..360)
        .map(|k| f64::from(k).to_radians())
        .map(|a| Point2::new(r * a.cos(), r * a.sin()))
        .collect();
    Region::new(vec![Loop::new(pts).unwrap()]).unwrap()
}

fn push_span_moves(ext_len: f64, arc_r: f64, dz_mid: f64) -> (PathBuilder, usize, usize, usize) {
    let z = -1.0;
    let p0 = Point3::new(-ext_len, -arc_r, z);
    let mut b = PathBuilder::new(Point3::new(p0.x, p0.y, 5.0));
    b.push(MoveKind::Plunge, p0, Some(100.0));
    let lead_at = b.moves_len();
    b.push(MoveKind::Feed, Point3::new(0.0, -arc_r, z), Some(500.0));
    b.push_arc(MoveKind::Feed, Point3::new(arc_r, 0.0, z), Some(500.0), Point2::new(0.0, 0.0), true);
    let walk_at = b.moves_len();
    b.push(MoveKind::Feed, Point3::new(arc_r, 10.0, z + dz_mid), Some(500.0));
    b.push(MoveKind::Feed, Point3::new(arc_r, 20.0, z), Some(500.0));
    let out_at = b.moves_len();
    b.push_arc(MoveKind::Feed, Point3::new(0.0, 20.0 + arc_r, z), Some(500.0), Point2::new(0.0, 20.0), true);
    b.push(MoveKind::Feed, Point3::new(-ext_len, 20.0 + arc_r, z), Some(500.0));
    (b, lead_at, walk_at, out_at)
}

#[test]
fn micro_tool_caps_wear_minimum_at_tool_radius() {
    // 0.4 mm tool -> r = 0.20 mm < 0.25 mm, so wear_lead_min is 0.20 mm (kills M2).
    let ok = wear_params(0.4, Side::Outside, 0.22, 0.22);
    assert!((wear_lead_min(&ok) - 0.20).abs() < 1e-12);
    assert!(check_wear_arc(&ok, "in", ok.lead, 0.22).is_ok());
    let short = check_wear_arc(&ok, "in", ok.lead, 0.19).unwrap_err().to_string();
    assert!(short.contains("at least 0.20 mm") && short.contains("0.190 mm"), "{short}");
}

#[test]
fn wear_arc_door_checks_radius_extension_and_sub_min_formatting() {
    // Zero extension names the straight extension (SHOULD-FIX 4).
    let p = wear_params(6.0, Side::Outside, 1.5, 0.0);
    let zero_ext = check_wear_arc(&p, "in", p.lead, 0.0).unwrap_err().to_string();
    assert!(zero_ext.contains("straight lead-in extension") && zero_ext.contains("0.25 mm"), "{zero_ext}");
    // Zero or tiny arc radius is refused by name (kills M3 and SHOULD-FIX 2).
    let zero_r = check_wear_arc(&p, "in", Lead::Arc { radius: 0.0 }, 0.3).unwrap_err().to_string();
    assert!(zero_r.contains("arc lead-in radius of at least 0.25 mm"), "{zero_r}");
    let tiny_r = check_wear_arc(&p, "in", Lead::Arc { radius: 0.1 }, 0.3).unwrap_err().to_string();
    assert!(tiny_r.contains("arc lead-in radius of at least 0.25 mm") && tiny_r.contains("0.100 mm"), "{tiny_r}");
    // Extension 0.2499 prints with 4 decimals so it never contradicts "at least 0.25 mm" (NIT).
    let near = check_wear_arc(&p, "in", Lead::Arc { radius: 1.5 }, 0.2499).unwrap_err().to_string();
    assert!(near.contains("at least 0.25 mm") && near.contains("0.2499 mm") && !near.contains("0.250 mm"), "{near}");
}

#[test]
fn push_wear_arcs_enforces_post_room_straight_arc_planar_and_g40_stand() {
    // Center region stands far to the right (+X >= 0.4), leaving huge air clearance at X <= 0.
    let wide_air = Region::new(vec![Loop::new(vec![
        Point2::new(5.0, -5.0), Point2::new(20.0, -5.0), Point2::new(20.0, 25.0), Point2::new(5.0, 25.0),
    ]).unwrap()]).unwrap();
    let p = wear_params(6.0, Side::Outside, 0.4, 0.3);

    // M4: room law shrunk straight to 0.20 mm (< 0.25 mm) despite wide wall clearance.
    let (mut b, lead_at, walk_at, out_at) = push_span_moves(0.20, 0.4, 0.0);
    let mut lim = None;
    let err = push_wear_arcs(&mut b, &wide_air, &p, lead_at, walk_at, out_at, &mut lim)
        .unwrap().unwrap_err().to_string();
    assert!(err.contains("at least 0.250 mm") && err.contains("0.200 mm"), "{err}");

    // SHOULD-FIX 2 post-room-law: room law shrunk lead arc radius to 0.15 mm (< 0.25 mm).
    let (mut b, lead_at, walk_at, out_at) = push_span_moves(0.30, 0.15, 0.0);
    let err = push_wear_arcs(&mut b, &wide_air, &p, lead_at, walk_at, out_at, &mut lim)
        .unwrap().unwrap_err().to_string();
    assert!(err.contains("arc lead-in radius of at least 0.250 mm") && err.contains("0.150 mm"), "{err}");

    // M10: non-planar walk mid-span refused by name.
    let (mut b, lead_at, walk_at, out_at) = push_span_moves(0.30, 0.4, 0.1);
    let err = push_wear_arcs(&mut b, &wide_air, &p, lead_at, walk_at, out_at, &mut lim)
        .unwrap().unwrap_err().to_string();
    assert!(err.contains("needs one planar feed walk between its leads"), "{err}");

    // BLOCKER: tight 7.0 mm bore (center radius 0.5 mm) where plunge stands 0.052 mm off the wall.
    let p_in = wear_params(6.0, Side::Inside, 0.4, 0.3);
    let tight_bore_center = circle_region(0.5);
    let z = -1.0;
    let mut b = PathBuilder::new(Point3::new(-0.2, -0.4, 5.0));
    b.push(MoveKind::Plunge, Point3::new(-0.2, -0.4, z), Some(100.0));
    let lead_at = b.moves_len();
    b.push(MoveKind::Feed, Point3::new(0.1, -0.4, z), Some(500.0));
    b.push_arc(MoveKind::Feed, Point3::new(0.5, 0.0, z), Some(500.0), Point2::new(0.1, 0.0), true);
    let walk_at = b.moves_len();
    b.push_arc(MoveKind::Feed, Point3::new(-0.5, 0.0, z), Some(500.0), Point2::new(0.0, 0.0), true);
    b.push_arc(MoveKind::Feed, Point3::new(0.5, 0.0, z), Some(500.0), Point2::new(0.0, 0.0), true);
    let out_at = b.moves_len();
    b.push_arc(MoveKind::Feed, Point3::new(0.1, 0.4, z), Some(500.0), Point2::new(0.1, 0.0), true);
    b.push(MoveKind::Feed, Point3::new(-0.2, 0.4, z), Some(500.0));
    let err = push_wear_arcs(&mut b, &tight_bore_center, &p_in, lead_at, walk_at, out_at, &mut lim)
        .unwrap().unwrap_err().to_string();
    assert!(err.contains("wall clearance at the uncompensated") && err.contains("0.053 mm"), "{err}");
}

#[test]
fn open_wear_perpendicular_push_span_still_requires_tool_radius() {
    // Kills M7: a Perpendicular wear lead shrunk below tool radius (1.0 < 3.0 mm)
    // must still be refused by open push_span even though 1.0 >= wear_lead_min (0.25 mm).
    let mut p = wear_params(6.0, Side::Auto, 1.5, 0.0);
    p.lead = Lead::Perpendicular { length: 5.0 };
    let mut b = PathBuilder::new(Point3::new(0.0, 4.0, 5.0));
    b.push(MoveKind::Plunge, Point3::new(0.0, 4.0, -2.0), Some(100.0));
    let lead_at = b.moves_len();
    b.push(MoveKind::Feed, Point3::new(0.0, 3.0, -2.0), Some(500.0));
    let walk_at = b.moves_len();
    b.push(MoveKind::Feed, Point3::new(40.0, 3.0, -2.0), Some(500.0));
    let out_at = b.moves_len();
    b.push(MoveKind::Feed, Point3::new(40.0, 8.0, -2.0), Some(500.0));
    let out_end = b.moves_len();
    let mut lim = None;
    let err = super::super::contour_comp_open::push_span(&mut b, &p, None, lead_at, walk_at, out_at, out_end, &mut lim)
        .unwrap_err().to_string();
    assert!(err.contains("at least 3.000 mm") && err.contains("got 1.000 mm"), "{err}");
}

#[test]
fn wear_limit_note_rounds_down_and_tightens_across_rings() {
    // 0.2996 must floor to 0.299 (never round up to 0.300); exact 0.300 stays 0.300.
    assert!((floor_mm3(0.2996) - 0.299).abs() < 1e-12);
    assert!((floor_mm3(0.300) - 0.300).abs() < 1e-12);
    let mut lim = None;
    tighten_wear_limit(&mut lim, 1.0);
    tighten_wear_limit(&mut lim, 0.2996);
    let note = wear_limit_note(lim).unwrap();
    assert!(note.contains("hold up to 0.299 mm") && note.contains("strictly below 0.299 mm"), "{note}");
}
