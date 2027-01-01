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
        assert!(
            err.contains("cannot engage or cancel with a Perpendicular lead") && err.contains("cut the neighbouring wall"),
            "{tag}: expected perpendicular wall-cut refusal, got {err}"
        );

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
        let mut p = wear_params(6.0, Side::Inside, lead_in, ext_in, Some(lead_out), ext_out);
        // Pin an explicit chord vertex so axis_reseat cannot move the seam to a flat midpoint.
        p.picks.start = vec![PathPick::xy(Point2::new(5.0, 0.0))];
        let path = contour(&bore10, &p).expect(tag);
        let (cnt, lim) = wear_limit(&path.notes);
        assert_eq!(cnt, 1);
        assert!((0.380..=0.405).contains(&lim), "{tag}: smooth bore seam skip must keep ~0.397 mm, got {lim}");
    }
}

#[test]
fn mixed_arc_perpendicular_on_outside_rect_ellipse_and_near_rib_posts_cleanly() {
    // SHOULD-FIX 1 (#9911):
    // 1. Rectangle (20,20)..(80,60), 12 mm mill, Outside, Wear, tol 0.01, Arc 2.0 ext 2.0 +
    //    Perpendicular 8.0, start picked at (20, 59) (1 mm below corner): straight run beside
    //    an outside corner must post cleanly (never falsely refused as an inside corner).
    let box_reg = Region::new(vec![rect(20.0, 20.0, 80.0, 60.0)]).unwrap();
    for (tag, lead_in, ext_in, lead_out, ext_out) in [
        ("arc-in-perp-out", Lead::Arc { radius: 2.0 }, 2.0, Lead::Perpendicular { length: 8.0 }, 0.0),
        ("perp-in-arc-out", Lead::Perpendicular { length: 8.0 }, 0.0, Lead::Arc { radius: 2.0 }, 2.0),
    ] {
        let mut p = wear_params(12.0, Side::Outside, lead_in, ext_in, Some(lead_out), ext_out);
        p.picks.start = vec![PathPick::xy(Point2::new(20.0, 59.0))];
        let path = contour(&box_reg, &p).unwrap_or_else(|e| panic!("{tag} must post cleanly: {e}"));
        let (cnt, lim) = wear_limit(&path.notes);
        assert_eq!(cnt, 1);
        assert!((0.400..=2.000).contains(&lim), "{tag} (20,59): expected usable wear limit, got {lim}");
    }

    // 2. Smooth ellipse (both Outside and Inside, start at axis end (15, 0)), mixed Arc/Perp
    //    must post cleanly without false inside-corner refusals.
    let ell_pts: Vec<Point2> = (0..180)
        .map(|k| std::f64::consts::TAU * (k as f64) / 180.0)
        .map(|a| Point2::new(15.0 * a.cos(), 10.0 * a.sin()))
        .collect();
    let ellipse = Region::new(vec![Loop::new(ell_pts).unwrap()]).unwrap();
    for (tag, side, lead_in, ext_in, lead_out, ext_out) in [
        ("outside-arc-perp", Side::Outside, Lead::Arc { radius: 1.0 }, 1.0, Lead::Perpendicular { length: 4.0 }, 0.0),
        ("outside-perp-arc", Side::Outside, Lead::Perpendicular { length: 4.0 }, 0.0, Lead::Arc { radius: 1.0 }, 1.0),
        ("inside-arc-perp", Side::Inside, Lead::Arc { radius: 1.0 }, 1.0, Lead::Perpendicular { length: 4.0 }, 0.0),
        ("inside-perp-arc", Side::Inside, Lead::Perpendicular { length: 4.0 }, 0.0, Lead::Arc { radius: 1.0 }, 1.0),
    ] {
        let mut p = wear_params(6.0, side, lead_in, ext_in, Some(lead_out), ext_out);
        p.picks.start = vec![PathPick::xy(Point2::new(15.0, 0.0))];
        let path = contour(&ellipse, &p).unwrap_or_else(|e| panic!("{tag} must post cleanly: {e}"));
        let (cnt, lim) = wear_limit(&path.notes);
        assert_eq!(cnt, 1);
        assert!(lim >= 0.250, "{tag}: expected wear limit >= 0.250 mm, got {lim}");
    }

    // 3. Kills probe threshold 0.005 -> 0.5: mixed Perp with an island leaving 0.100 mm beside G40
    //    (island offset spans X 30.10..36.70, Y 3.50..10.10; G40 ends at (30, 11), 0.90 mm clear)
    //    must post with ~0.097 mm (not falsely refuse if probe were raised to 0.5 mm).
    let near_rib = Region::new(vec![rect(0.0, 0.0, 60.0, 40.0), rect(33.10, 6.50, 33.70, 7.10)]).unwrap();
    let mut p_rib = wear_params(6.0, Side::Inside, Lead::Arc { radius: 0.4 }, 0.4, Some(Lead::Perpendicular { length: 8.0 }), 0.0);
    p_rib.picks.start = vec![PathPick::xy(Point2::new(30.0, 0.0))];
    let path_rib = contour(&near_rib, &p_rib).expect("near-rib mixed perp must post cleanly");
    let (_, lim_rib) = wear_limit(&path_rib.notes);
    assert!((0.085..=0.105).contains(&lim_rib), "near-rib mixed perp should tighten to ~0.097 mm, got {lim_rib}");
}

#[test]
fn chorded_boss_and_pocket_fillets_keep_nonzero_wear_limit() {
    // SHOULD-FIX 2 (#9911):
    // 1. Boss r = 10 drawn as 60 chords, Outside, 6 mm mill, Arc 1.0 ext 1.0 both ends
    //    must keep a positive wear limit (never collapse to 0.000 mm).
    let boss60: Vec<Point2> = (0..60)
        .map(|k| std::f64::consts::TAU * (k as f64) / 60.0)
        .map(|a| Point2::new(10.0 * a.cos(), 10.0 * a.sin()))
        .collect();
    let boss_reg = Region::new(vec![Loop::new(boss60).unwrap()]).unwrap();
    let p_boss = wear_params(6.0, Side::Outside, Lead::Arc { radius: 1.0 }, 1.0, None, 1.0);
    let (_, lim_boss) = wear_limit(&contour(&boss_reg, &p_boss).expect("60-chord boss").notes);
    assert!(lim_boss >= 0.200, "60-chord r=10 boss must keep >= 0.200 mm, got {lim_boss}");

    // 2. 60 x 40 pocket with r = 10 corner fillets drawn as 4 chords and 8 chords each,
    //    Inside, 6 mm mill, Arc 1.0 ext 1.0 both ends: test both the fillet tangent vertex
    //    (50, 0) and the fillet midpoint (57.071, 2.929). At (50, 0) on 8-chord and at
    //    (57.071, 2.929) on 4-chord, `lead_fit`/`lead_ext` shrinks a lead or extension to
    //    0.250 mm (~0.246-0.247 mm limit); at (50, 0) on 4-chord and (57.071, 2.929) on
    //    8-chord, `lead_seam` mirrors the 1.0 mm arc lead and `arc_corner_trim` keeps ~0.942 mm.
    let filleted_pocket = |chords: usize| {
        let corners = [
            (50.0, 10.0, -std::f64::consts::FRAC_PI_2, 0.0),
            (50.0, 30.0, 0.0, std::f64::consts::FRAC_PI_2),
            (10.0, 30.0, std::f64::consts::FRAC_PI_2, std::f64::consts::PI),
            (10.0, 10.0, std::f64::consts::PI, 1.5 * std::f64::consts::PI),
        ];
        let mut pts = Vec::new();
        for (cx, cy, a0, a1) in corners {
            for k in 0..=chords {
                let a = a0 + (a1 - a0) * (k as f64) / (chords as f64);
                pts.push(Point2::new(cx + 10.0 * a.cos(), cy + 10.0 * a.sin()));
            }
        }
        Region::new(vec![Loop::new(pts).unwrap()]).unwrap()
    };
    for (chords, tag, start, min_lim) in [
        (4usize, "tangent", Point2::new(50.0, 0.0), 0.800),
        (4usize, "mid-fillet", Point2::new(57.071, 2.929), 0.200),
        (8usize, "tangent", Point2::new(50.0, 0.0), 0.200),
        (8usize, "mid-fillet", Point2::new(57.071, 2.929), 0.800),
    ] {
        let pocket = filleted_pocket(chords);
        let mut p = wear_params(6.0, Side::Inside, Lead::Arc { radius: 1.0 }, 1.0, None, 1.0);
        p.picks.start = vec![PathPick::xy(start)];
        let (_, lim) = wear_limit(&contour(&pocket, &p).expect("filleted pocket").notes);
        assert!(lim >= min_lim, "{chords}-chord R10 fillet ({tag}) must keep >= {min_lim} mm, got {lim}");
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
