//! Unit tests for wear-compensation straight+arc lead laws (#9911):
//! micro-tool radius cap, arc radius floor, sub-min formatting, post-room
//! straight/arc checks, planar walk check, uncompensated pass-move stands,
//! opposing-wall / corner-step limits, inch-rounding margin, and note unification.
//! Provenance: synthetic 2D geometry fixtures.

use super::*;
use crate::cl::ArcPlane;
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

fn push_span_moves(ext_len: f64, arc_r: f64, dz_mid: f64) -> (PathBuilder, PassSlice) {
    let z = -1.0;
    let p0 = Point3::new(-ext_len, -arc_r, z);
    let mut b = PathBuilder::new(Point3::new(p0.x, p0.y, 5.0));
    let pass_at = b.moves_len();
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
    (b, PassSlice { pass_at, lead_at, walk_at, out_at })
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
    // Zero extension names the straight extension.
    let p = wear_params(6.0, Side::Outside, 1.5, 0.0);
    let zero_ext = check_wear_arc(&p, "in", p.lead, 0.0).unwrap_err().to_string();
    assert!(zero_ext.contains("straight lead-in extension") && zero_ext.contains("0.25 mm"), "{zero_ext}");
    // Zero or tiny arc radius is refused by name (kills M3).
    let zero_r = check_wear_arc(&p, "in", Lead::Arc { radius: 0.0 }, 0.3).unwrap_err().to_string();
    assert!(zero_r.contains("arc lead-in radius of at least 0.25 mm"), "{zero_r}");
    let tiny_r = check_wear_arc(&p, "in", Lead::Arc { radius: 0.1 }, 0.3).unwrap_err().to_string();
    assert!(tiny_r.contains("arc lead-in radius of at least 0.25 mm") && tiny_r.contains("0.100 mm"), "{tiny_r}");
    // Extension 0.2499 prints with 4 decimals so it never contradicts "at least 0.25 mm".
    let near = check_wear_arc(&p, "in", Lead::Arc { radius: 1.5 }, 0.2499).unwrap_err().to_string();
    assert!(near.contains("at least 0.25 mm") && near.contains("0.2499 mm") && !near.contains("0.250 mm"), "{near}");
}

#[test]
fn push_wear_arcs_enforces_post_room_straight_arc_and_planar_feed_walk() {
    let wide_air = Region::new(vec![Loop::new(vec![
        Point2::new(5.0, -5.0), Point2::new(20.0, -5.0), Point2::new(20.0, 25.0), Point2::new(5.0, 25.0),
    ]).unwrap()]).unwrap();
    let p = wear_params(6.0, Side::Outside, 0.4, 0.3);
    let mut lim = None;

    // M4: room law shrunk straight to 0.20 mm (< 0.25 mm) despite wide wall clearance.
    let (mut b, slice) = push_span_moves(0.20, 0.4, 0.0);
    let err = push_wear_arcs(&mut b, &wide_air, &p, slice, &mut lim).unwrap().unwrap_err().to_string();
    assert!(err.contains("at least 0.250 mm") && err.contains("0.200 mm"), "{err}");

    // Post-room-law lead arc radius below 0.25 mm.
    let (mut b, slice) = push_span_moves(0.30, 0.15, 0.0);
    let err = push_wear_arcs(&mut b, &wide_air, &p, slice, &mut lim).unwrap().unwrap_err().to_string();
    assert!(err.contains("arc lead-in radius of at least 0.250 mm") && err.contains("0.150 mm"), "{err}");

    // M10a: non-planar walk mid-span refused by name.
    let (mut b, slice) = push_span_moves(0.30, 0.4, 0.1);
    let err = push_wear_arcs(&mut b, &wide_air, &p, slice, &mut lim).unwrap().unwrap_err().to_string();
    assert!(err.contains("needs one planar feed walk between its leads"), "{err}");

    // M10b: ramped lead-in (`m_in.from.z != z`) refused by name.
    let z = -1.0;
    let mut b = PathBuilder::new(Point3::new(-0.3, -0.4, 5.0));
    let pass_at = b.moves_len();
    b.push(MoveKind::Plunge, Point3::new(-0.3, -0.4, z + 0.5), Some(100.0));
    let lead_at = b.moves_len();
    b.push(MoveKind::Feed, Point3::new(0.0, -0.4, z), Some(500.0));
    b.push_arc(MoveKind::Feed, Point3::new(0.4, 0.0, z), Some(500.0), Point2::new(0.0, 0.0), true);
    let walk_at = b.moves_len();
    b.push(MoveKind::Feed, Point3::new(0.4, 20.0, z), Some(500.0));
    let out_at = b.moves_len();
    b.push_arc(MoveKind::Feed, Point3::new(0.0, 20.4, z), Some(500.0), Point2::new(0.0, 20.0), true);
    b.push(MoveKind::Feed, Point3::new(-0.3, 20.4, z), Some(500.0));
    let err = push_wear_arcs(&mut b, &wide_air, &p, PassSlice { pass_at, lead_at, walk_at, out_at }, &mut lim)
        .unwrap().unwrap_err().to_string();
    assert!(err.contains("needs one planar feed walk between its leads"), "{err}");

    // M10c: non-Feed move (Plunge) inside the span refused by name.
    let mut b = PathBuilder::new(Point3::new(-0.3, -0.4, 5.0));
    let pass_at = b.moves_len();
    b.push(MoveKind::Plunge, Point3::new(-0.3, -0.4, z), Some(100.0));
    let lead_at = b.moves_len();
    b.push(MoveKind::Feed, Point3::new(0.0, -0.4, z), Some(500.0));
    b.push_arc(MoveKind::Feed, Point3::new(0.4, 0.0, z), Some(500.0), Point2::new(0.0, 0.0), true);
    let walk_at = b.moves_len();
    b.push(MoveKind::Plunge, Point3::new(0.4, 20.0, z), Some(500.0));
    let out_at = b.moves_len();
    b.push_arc(MoveKind::Feed, Point3::new(0.0, 20.4, z), Some(500.0), Point2::new(0.0, 20.0), true);
    b.push(MoveKind::Feed, Point3::new(-0.3, 20.4, z), Some(500.0));
    let err = push_wear_arcs(&mut b, &wide_air, &p, PassSlice { pass_at, lead_at, walk_at, out_at }, &mut lim)
        .unwrap().unwrap_err().to_string();
    assert!(err.contains("needs one planar feed walk between its leads"), "{err}");
}

#[test]
fn push_wear_arcs_checks_plunge_cancel_and_uncompensated_entry_exit_separately() {
    // Kills N1 (plunge-only tight) and N2 (cancel-only tight) independently,
    // plus N6 (stand strictly tighter than lead/arc sets wear_limit) and
    // BLOCKER uncompensated vertical entry arc / post-G40 extension moves.
    let p_in = wear_params(6.0, Side::Inside, 0.4, 0.3);
    let bore_c = circle_region(0.6); // r_center = 0.60 mm (7.2 mm bore)
    let z = -1.0;

    // N1: plunge at (-0.10, -0.40) -> stand 0.188 mm (< 0.25); cancel at (0.10, +0.25) -> stand 0.331 mm (>= 0.25).
    // Pass `pass_at = lead_at` so only the `m_in.from` check covers plunge.
    let mut b = PathBuilder::new(Point3::new(-0.10, -0.40, z));
    let lead_at = b.moves_len();
    b.push(MoveKind::Feed, Point3::new(0.20, -0.40, z), Some(500.0));
    b.push_arc(MoveKind::Feed, Point3::new(0.60, 0.0, z), Some(500.0), Point2::new(0.20, 0.0), true);
    let walk_at = b.moves_len();
    b.push_arc(MoveKind::Feed, Point3::new(-0.60, 0.0, z), Some(500.0), Point2::new(0.0, 0.0), true);
    b.push_arc(MoveKind::Feed, Point3::new(0.60, 0.0, z), Some(500.0), Point2::new(0.0, 0.0), true);
    let out_at = b.moves_len();
    b.push_arc(MoveKind::Feed, Point3::new(0.35, 0.25, z), Some(500.0), Point2::new(0.35, 0.0), true);
    b.push(MoveKind::Feed, Point3::new(0.10, 0.25, z), Some(500.0));
    let mut lim = None;
    let err_n1 = push_wear_arcs(&mut b, &bore_c, &p_in, PassSlice { pass_at: lead_at, lead_at, walk_at, out_at }, &mut lim)
        .unwrap().unwrap_err().to_string();
    assert!(err_n1.contains("uncompensated plunge before G41/G42"), "{err_n1}");

    // N2: plunge at (0.10, -0.25) -> stand 0.331 mm (>= 0.25); cancel at (-0.10, +0.40) -> stand 0.188 mm (< 0.25).
    let mut b = PathBuilder::new(Point3::new(0.10, -0.25, z));
    let lead_at = b.moves_len();
    b.push(MoveKind::Feed, Point3::new(0.35, -0.25, z), Some(500.0));
    b.push_arc(MoveKind::Feed, Point3::new(0.60, 0.0, z), Some(500.0), Point2::new(0.35, 0.0), true);
    let walk_at = b.moves_len();
    b.push_arc(MoveKind::Feed, Point3::new(-0.60, 0.0, z), Some(500.0), Point2::new(0.0, 0.0), true);
    b.push_arc(MoveKind::Feed, Point3::new(0.60, 0.0, z), Some(500.0), Point2::new(0.0, 0.0), true);
    let out_at = b.moves_len();
    b.push_arc(MoveKind::Feed, Point3::new(0.20, 0.40, z), Some(500.0), Point2::new(0.20, 0.0), true);
    b.push(MoveKind::Feed, Point3::new(-0.10, 0.40, z), Some(500.0));
    let err_n2 = push_wear_arcs(&mut b, &bore_c, &p_in, PassSlice { pass_at: lead_at, lead_at, walk_at, out_at }, &mut lim)
        .unwrap().unwrap_err().to_string();
    assert!(err_n2.contains("uncompensated cancel end after G40"), "{err_n2}");

    // N6: r_center = 0.75 mm, Arc 0.40, ext 0.40 -> plunge/cancel stand = 0.347 mm < 0.400 mm.
    let p_n6 = wear_params(6.0, Side::Inside, 0.40, 0.40);
    let bore_n6 = circle_region(0.75);
    let mut b = PathBuilder::new(Point3::new(-0.05, -0.40, z));
    let lead_at = b.moves_len();
    b.push(MoveKind::Feed, Point3::new(0.35, -0.40, z), Some(500.0));
    b.push_arc(MoveKind::Feed, Point3::new(0.75, 0.0, z), Some(500.0), Point2::new(0.35, 0.0), true);
    let walk_at = b.moves_len();
    b.push_arc(MoveKind::Feed, Point3::new(-0.75, 0.0, z), Some(500.0), Point2::new(0.0, 0.0), true);
    b.push_arc(MoveKind::Feed, Point3::new(0.75, 0.0, z), Some(500.0), Point2::new(0.0, 0.0), true);
    let out_at = b.moves_len();
    b.push_arc(MoveKind::Feed, Point3::new(0.35, 0.40, z), Some(500.0), Point2::new(0.35, 0.0), true);
    b.push(MoveKind::Feed, Point3::new(-0.05, 0.40, z), Some(500.0));
    let mut lim_n6 = None;
    push_wear_arcs(&mut b, &bore_n6, &p_n6, PassSlice { pass_at: lead_at, lead_at, walk_at, out_at }, &mut lim_n6)
        .unwrap().expect("N6 bore valid");
    let v = lim_n6.expect("wear limit recorded");
    assert!(v < 0.360 && v > 0.330, "stand (~0.347 mm) must bound wear_limit, got {v}");

    // BLOCKER Job B unit pin: vertical G19 entry arc in pass_at..first touching opposite wall Y=14.
    let slot_c = Region::new(vec![Loop::new(vec![
        Point2::new(6.0, 6.0), Point2::new(54.0, 6.0), Point2::new(54.0, 14.0), Point2::new(6.0, 14.0),
    ]).unwrap()]).unwrap();
    let p_arc_entry = wear_params(12.0, Side::Inside, 1.0, 3.0);
    let mut b = PathBuilder::new(Point3::new(29.0, 14.0, 0.0));
    let pass_at = b.moves_len();
    b.push_arc_in(MoveKind::Feed, Point3::new(29.0, 10.0, -4.0), Some(500.0), Point2::new(10.0, 0.0), false, ArcPlane::Yz);
    let lead_at = b.moves_len();
    b.push(MoveKind::Feed, Point3::new(29.0, 7.0, -4.0), Some(500.0));
    b.push_arc(MoveKind::Feed, Point3::new(30.0, 6.0, -4.0), Some(500.0), Point2::new(30.0, 7.0), true);
    let walk_at = b.moves_len();
    b.push(MoveKind::Feed, Point3::new(54.0, 6.0, -4.0), Some(500.0));
    b.push(MoveKind::Feed, Point3::new(54.0, 14.0, -4.0), Some(500.0));
    b.push(MoveKind::Feed, Point3::new(6.0, 14.0, -4.0), Some(500.0));
    b.push(MoveKind::Feed, Point3::new(6.0, 6.0, -4.0), Some(500.0));
    b.push(MoveKind::Feed, Point3::new(30.0, 6.0, -4.0), Some(500.0));
    let out_at = b.moves_len();
    b.push_arc(MoveKind::Feed, Point3::new(31.0, 7.0, -4.0), Some(500.0), Point2::new(30.0, 7.0), true);
    b.push(MoveKind::Feed, Point3::new(31.0, 10.0, -4.0), Some(500.0));
    let mut lim_b = None;
    let err_b = push_wear_arcs(&mut b, &slot_c, &p_arc_entry, PassSlice { pass_at, lead_at, walk_at, out_at }, &mut lim_b)
        .unwrap().unwrap_err().to_string();
    assert!(err_b.contains("wall clearance on the uncompensated entry or lead move before G41/G42"), "{err_b}");
}

#[test]
fn open_wear_push_span_enforces_tool_radius_and_planar_feed_walk() {
    // Kills M7 (Perpendicular wear lead shrunk below tool radius refused) and
    // M10 on open push_span (non-planar Z and non-Feed move inside span).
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

    for (dz, kind) in [(0.1, MoveKind::Feed), (0.0, MoveKind::Plunge)] {
        let mut b = PathBuilder::new(Point3::new(0.0, 8.0, 5.0));
        b.push(MoveKind::Plunge, Point3::new(0.0, 8.0, -2.0), Some(100.0));
        let lead_at = b.moves_len();
        b.push(MoveKind::Feed, Point3::new(0.0, 3.0, -2.0), Some(500.0));
        let walk_at = b.moves_len();
        b.push(kind, Point3::new(40.0, 3.0, -2.0 + dz), Some(500.0));
        let out_at = b.moves_len();
        b.push(MoveKind::Feed, Point3::new(40.0, 8.0, -2.0), Some(500.0));
        let out_end = b.moves_len();
        let err = super::super::contour_comp_open::push_span(&mut b, &p, None, lead_at, walk_at, out_at, out_end, &mut lim)
            .unwrap_err().to_string();
        assert!(err.contains("needs one planar feed walk between its leads"), "dz={dz} kind={kind:?}: {err}");
    }
}

#[test]
fn wear_limit_note_floors_reserves_inch_margin_and_unifies_multiple_notes() {
    // Kills N7 (floor vs round-to-nearest) and NIT (inch 4-decimal rounding margin):
    // 0.250 - 0.0026 = 0.2474 -> 0.247 mm (< 0.0098 in = 0.2489 mm).
    // 0.3022 - 0.0026 = 0.2996 -> floors to 0.299 (never rounds up to 0.300).
    assert!((floor_mm3(0.2996) - 0.299).abs() < 1e-12);
    assert!((floor_mm3(0.300) - 0.300).abs() < 1e-12);
    let n25 = wear_limit_note(Some(0.250)).unwrap();
    assert!(n25.contains("hold up to 0.247 mm") && n25.contains("strictly below 0.247 mm"), "{n25}");
    let mut lim = None;
    tighten_wear_limit(&mut lim, 1.0);
    tighten_wear_limit(&mut lim, 0.3022);
    let note = wear_limit_note(lim).unwrap();
    assert!(note.contains("hold up to 0.299 mm") && note.contains("strictly below 0.299 mm"), "{note}");

    // Unifying multiple band/chain wear-limit notes keeps one single tightest note in either order.
    for order in [[0.500, 0.250, 1.000], [0.250, 0.500, 1.000], [1.000, 0.500, 0.250]] {
        let mut notes = vec!["other: keep me".to_string()];
        for v in order {
            note_wear_limit(&mut notes, Some(v));
        }
        let wear: Vec<&String> = notes.iter().filter(|n| n.starts_with(WEAR_NOTE_PREFIX)).collect();
        assert_eq!(wear.len(), 1, "one unified note for {order:?}: {notes:?}");
        assert!(wear[0].contains("hold up to 0.247 mm"), "{order:?}: {}", wear[0]);
        assert!(notes.contains(&"other: keep me".to_string()));
    }
}

#[test]
fn uncompensated_xy_arc_subtracts_chord_sag_and_open_wall_arcs_bound_stand() {
    // Kills contour_comp_wear_clear.rs:118 (XY arc chord sag = 0.001 mm).
    // `wide_air` keeps X < 5.0 as legal Outside air; an uncompensated XY quarter-arc
    // in pass_at..first ending at (4.7495, 10.0) stands 0.2505 mm from X = 5.0 ->
    // subtracting 0.001 mm chord sag gives 0.2495 < 0.250 (refused), while 4.7475 passes.
    let wide_air = Region::new(vec![Loop::new(vec![
        Point2::new(5.0, -5.0), Point2::new(20.0, -5.0), Point2::new(20.0, 25.0), Point2::new(5.0, 25.0),
    ]).unwrap()]).unwrap();
    let p = wear_params(6.0, Side::Outside, 0.4, 0.3);
    let build_with_arc = |x_end: f64| {
        let z = -1.0;
        let mut b = PathBuilder::new(Point3::new(x_end - 2.0, 8.0, 5.0));
        let pass_at = b.moves_len();
        b.push(MoveKind::Plunge, Point3::new(x_end - 2.0, 8.0, z), Some(100.0));
        b.push_arc(MoveKind::Feed, Point3::new(x_end, 10.0, z), Some(500.0), Point2::new(x_end - 2.0, 10.0), true);
        b.push(MoveKind::Feed, Point3::new(-0.3, -0.4, z), Some(500.0));
        let lead_at = b.moves_len();
        b.push(MoveKind::Feed, Point3::new(0.0, -0.4, z), Some(500.0));
        b.push_arc(MoveKind::Feed, Point3::new(0.4, 0.0, z), Some(500.0), Point2::new(0.0, 0.0), true);
        let walk_at = b.moves_len();
        b.push(MoveKind::Feed, Point3::new(0.4, 20.0, z), Some(500.0));
        let out_at = b.moves_len();
        b.push_arc(MoveKind::Feed, Point3::new(0.0, 20.4, z), Some(500.0), Point2::new(0.0, 20.0), true);
        b.push(MoveKind::Feed, Point3::new(-0.3, 20.4, z), Some(500.0));
        (b, PassSlice { pass_at, lead_at, walk_at, out_at })
    };
    let mut lim = None;
    let (mut b_tight, s_tight) = build_with_arc(4.7495);
    let err = push_wear_arcs(&mut b_tight, &wide_air, &p, s_tight, &mut lim).unwrap().unwrap_err().to_string();
    assert!(err.contains("wall clearance on the uncompensated entry or lead move before G41/G42"), "{err}");
    let (mut b_ok, s_ok) = build_with_arc(4.7475);
    assert!(push_wear_arcs(&mut b_ok, &wide_air, &p, s_ok, &mut lim).unwrap().is_ok());

    // Kills contour_comp_wear_clear.rs:233 (wall arcs in open stand):
    // open walk = 180 deg CCW bore arc (r_c = 0.50 -> wall R = 3.50) + straight leg X = -0.50 (wall X = -3.50).
    // Plunge at (-0.20, 0.40) stands 0.324 mm from the straight wall (>= 0.25) but only 0.053 mm from the wall arc (< 0.25).
    let z = -1.0;
    let p_open = wear_params(6.0, Side::Auto, 0.4, 0.3);
    let mut bo = PathBuilder::new(Point3::new(-0.20, 0.40, 5.0));
    bo.push(MoveKind::Plunge, Point3::new(-0.20, 0.40, z), Some(100.0));
    let lead_at = bo.moves_len();
    bo.push(MoveKind::Feed, Point3::new(0.10, 0.40, z), Some(500.0));
    bo.push_arc(MoveKind::Feed, Point3::new(0.50, 0.0, z), Some(500.0), Point2::new(0.10, 0.0), false);
    let walk_at = bo.moves_len();
    bo.push_arc(MoveKind::Feed, Point3::new(-0.50, 0.0, z), Some(500.0), Point2::new(0.0, 0.0), true);
    bo.push(MoveKind::Feed, Point3::new(-0.50, -10.0, z), Some(500.0));
    let out_at = bo.moves_len();
    bo.push_arc(MoveKind::Feed, Point3::new(-0.10, -10.40, z), Some(500.0), Point2::new(-0.10, -10.0), true);
    bo.push(MoveKind::Feed, Point3::new(0.20, -10.40, z), Some(500.0));
    let out_end = bo.moves_len();
    let stand = super::super::contour_comp_wear_clear::open_g40_stand(
        Point2::new(-0.20, 0.40), None, &bo.moves()[walk_at..out_at], 3.0, true,
    );
    assert!((0.048..=0.058).contains(&stand), "wall arc stand must be ~0.053 mm, got {stand}");
    let mut lim_o = None;
    let err_o = super::super::contour_comp_wear_clear::check_open_wear_short_span(
        bo.moves(), &p_open, None, lead_at, lead_at, walk_at, out_at, out_end - 1, out_end,
        (true, true), (0.25, 0.25), &mut lim_o,
    ).unwrap_err().to_string();
    assert!(err_o.contains("wall clearance at the uncompensated plunge before G41/G42"), "{err_o}");
}
