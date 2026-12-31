//! Wear-compensation lead-arc, mixed-Perpendicular seam-corner, smooth-bore
//! seam-skip, and curved-outline pins (#9911).
//!
//! Gate map (M4.4): covers camcraft_motion::machining2d (contour_comp_wear,
//! contour_comp_wear_gap, contour_comp_wear_bvh).
//! Provenance: synthetic 2D geometry fixtures.

use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::links::{Approach, Compensation, Links};
use camcraft_motion::machining2d::{ContourParams, Lead, Side, contour};
use camcraft_motion::path_picks::PathPick;

fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Loop {
    Loop::new(vec![
        Point2::new(x0, y0),
        Point2::new(x1, y0),
        Point2::new(x1, y1),
        Point2::new(x0, y1),
    ])
    .unwrap()
}

fn wear_params(diam: f64, side: Side, lead: Lead, ext_in: f64, lead_out: Option<Lead>, ext_out: f64) -> ContourParams {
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
        lead,
        tolerance: 0.01,
        tab_count: 0,
        tab_width: 0.0,
        tab_height: 0.0,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        blend_turns: false,
        blend_radius: None,
        links: Links {
            approach: Approach {
                compensation: Compensation::Wear,
                ext_in,
                ext_out,
                lead_out,
                ..Approach::DEFAULT
            },
            ..Links::PLANAR
        },
        picks: Default::default(),
        stock_footprint: None,
        stock_solid: None,
    }
}

fn wear_limit(notes: &[String]) -> (usize, f64) {
    let matching: Vec<&String> = notes
        .iter()
        .filter(|n| n.contains("wear compensation: leads, stands, wall gaps, and arcs hold up to"))
        .collect();
    let val = matching
        .first()
        .and_then(|n| n.split("hold up to ").nth(1))
        .and_then(|s| s.split(" mm").next())
        .and_then(|s| s.parse::<f64>().ok())
        .unwrap_or_else(|| panic!("missing wear-limit note in {notes:?}"));
    (matching.len(), val)
}

#[test]
fn mixed_arc_perpendicular_at_inside_corner_seam_refuses_in_both_orders() {
    // BLOCKER (#9911): 60 x 40 pocket with 8 mm 45-degree chamfers, 6 mm mill, Inside, Wear,
    // start picked at the 45-degree inside corner (70.757, 33). Both mixed Arc/Perpendicular
    // orders must refuse because a perpendicular G41/G40 block cuts the neighbouring chamfer wall;
    // picking a straight run (50, 30) on the same pocket succeeds cleanly.
    let pocket = Region::new(vec![Loop::new(vec![
        Point2::new(28.0, 30.0),
        Point2::new(72.0, 30.0),
        Point2::new(80.0, 38.0),
        Point2::new(80.0, 62.0),
        Point2::new(72.0, 70.0),
        Point2::new(28.0, 70.0),
        Point2::new(20.0, 62.0),
        Point2::new(20.0, 38.0),
    ]).unwrap()]).unwrap();

    for (tag, corner, lead_in, ext_in, lead_out, ext_out) in [
        ("arc-in-perp-out", Point2::new(70.757, 33.0), Lead::Arc { radius: 1.0 }, 1.0, Lead::Perpendicular { length: 4.0 }, 0.0),
        ("perp-in-arc-out", Point2::new(29.243, 33.0), Lead::Perpendicular { length: 4.0 }, 0.0, Lead::Arc { radius: 1.0 }, 1.0),
    ] {
        let mut p_corner = wear_params(6.0, Side::Inside, lead_in, ext_in, Some(lead_out), ext_out);
        p_corner.picks.start = vec![PathPick::xy(corner)];
        let err = contour(&pocket, &p_corner).expect_err(tag).to_string();
        assert!(err.contains("inside corner"), "{tag}: expected inside-corner refusal, got {err}");

        let mut p_straight = wear_params(6.0, Side::Inside, lead_in, ext_in, Some(lead_out), ext_out);
        p_straight.picks.start = vec![PathPick::xy(Point2::new(50.0, 30.0))];
        let ok = contour(&pocket, &p_straight).expect("straight-run control");
        let (cnt, lim) = wear_limit(&ok.notes);
        assert_eq!(cnt, 1);
        assert!((0.990..=1.000).contains(&lim), "{tag} straight control: expected ~0.997 mm, got {lim}");
    }
}

#[test]
fn lead_in_and_lead_out_arcs_each_bound_wear_limit_against_adjacent_pin() {
    // Kills contour_comp_wear_gap.rs:156 (lead-in arc) and :164 (lead-out arc) independently:
    // 40 x 40 boss (X0..40, Y0..40), Outside, 6 mm mill, Arc 5.0, ext 1.0, picked (20, 0).
    // A 1 x 1 pin placed inside the lead-in arc quadrant (X20.1..21.1, Y-7.9..-6.9) or mirrored
    // inside the lead-out arc quadrant (X18.9..19.9, Y-7.9..-6.9) stays 3.90 mm from both the
    // boss wall and the G41/G40 straight (D <= 0.450 mm), while the 5.0 - D lead arc drops the
    // safe wear limit to ~0.219 mm (2x tighter than 0.447 mm).
    let boss = rect(0.0, 0.0, 40.0, 40.0);
    let mut p = wear_params(6.0, Side::Outside, Lead::Arc { radius: 5.0 }, 1.0, None, 1.0);
    p.picks.start = vec![PathPick::xy(Point2::new(20.0, 0.0))];

    let reg_in = Region::new(vec![boss.clone(), rect(20.1, -7.9, 21.1, -6.9)]).unwrap();
    let (_, lim_in) = wear_limit(&contour(&reg_in, &p).expect("lead-in arc pin").notes);
    assert!((0.200..=0.235).contains(&lim_in), "lead-in arc pin must bound limit to ~0.219 mm (not ~0.447), got {lim_in}");

    let reg_out = Region::new(vec![boss, rect(18.9, -7.9, 19.9, -6.9)]).unwrap();
    let (_, lim_out) = wear_limit(&contour(&reg_out, &p).expect("lead-out arc pin").notes);
    assert!((0.200..=0.235).contains(&lim_out), "lead-out arc pin must bound limit to ~0.219 mm (not ~0.447), got {lim_out}");
}

#[test]
fn mixed_perpendicular_on_smooth_circular_bore_keeps_wear_limit_via_seam_skip() {
    // Kills contour_comp_wear_gap.rs:135 (G41 seam skip) and :148 (G40 seam skip) independently:
    // 10 mm bore (r_c = 2.0 mm) discretized at 48 chords (sagitta ~0.0043 mm < tol 0.01, turn 7.5 deg).
    // Without AtSeam on G41 or G40, the bore's own polygon chord collapses the limit to ~0.044 mm.
    let pts: Vec<Point2> = (0..48)
        .map(|k| std::f64::consts::TAU * (k as f64) / 48.0)
        .map(|a| Point2::new(5.0 * a.cos(), 5.0 * a.sin()))
        .collect();
    let bore10 = Region::new(vec![Loop::new(pts).unwrap()]).unwrap();

    for (tag, lead_in, ext_in, lead_out, ext_out) in [
        ("perp-in-arc-out", Lead::Perpendicular { length: 3.0 }, 0.0, Lead::Arc { radius: 0.4 }, 0.4),
        ("arc-in-perp-out", Lead::Arc { radius: 0.4 }, 0.4, Lead::Perpendicular { length: 3.0 }, 0.0),
    ] {
        let p = wear_params(6.0, Side::Inside, lead_in, ext_in, Some(lead_out), ext_out);
        let path = contour(&bore10, &p).expect(tag);
        let (cnt, lim) = wear_limit(&path.notes);
        assert_eq!(cnt, 1);
        assert!((0.380..=0.405).contains(&lim), "{tag}: smooth bore seam skip must keep ~0.397 mm, got {lim}");
    }
}

#[test]
fn closed_ellipse_and_pocket_island_keep_full_wear_limit_without_chord_sag() {
    // SHOULD-FIX 1 (#9911): exact arc-to-segment distance prevents convex outside-curve and
    // island-corner arcs from collapsing to 0.000 mm under wear compensation.
    let ell_pts: Vec<Point2> = (0..180)
        .map(|k| std::f64::consts::TAU * (k as f64) / 180.0)
        .map(|a| Point2::new(15.0 * a.cos(), 8.0 * a.sin()))
        .collect();
    let ellipse = Region::new(vec![Loop::new(ell_pts).unwrap()]).unwrap();
    let p_out = wear_params(6.0, Side::Outside, Lead::Arc { radius: 1.0 }, 1.0, None, 1.0);
    let (_, lim_ell) = wear_limit(&contour(&ellipse, &p_out).expect("closed ellipse").notes);
    assert!((0.990..=1.000).contains(&lim_ell), "closed ellipse must keep ~0.997 mm, got {lim_ell}");

    let pocket_island = Region::new(vec![rect(0.0, 0.0, 40.0, 40.0), rect(15.0, 15.0, 25.0, 25.0)]).unwrap();
    let p_in = wear_params(6.0, Side::Inside, Lead::Arc { radius: 1.0 }, 1.0, None, 1.0);
    let (_, lim_isl) = wear_limit(&contour(&pocket_island, &p_in).expect("pocket with island").notes);
    assert!((0.990..=1.000).contains(&lim_isl), "pocket with island must keep ~0.997 mm, got {lim_isl}");
}
