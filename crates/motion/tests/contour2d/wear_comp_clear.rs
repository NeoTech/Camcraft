//! Uncompensated pass-move clearance, independent plunge/cancel stand pins,
//! opposing-wall free-width limits, and inch-rounding margin for 2D Contour
//! wear compensation (#9911).
//!
//! Gate map (M4.4): covers camcraft_motion::machining2d (contour,
//! contour_comp_wear, contour_comp_wear_clear, contour_comp_wear_gap).
//! Provenance: synthetic 2D geometry fixtures.

use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::links::{Approach, Compensation, Links};
use camcraft_motion::machining2d::{ContourParams, Lead, Side, contour};

fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Loop {
    Loop::new(vec![
        Point2::new(x0, y0),
        Point2::new(x1, y0),
        Point2::new(x1, y1),
        Point2::new(x0, y1),
    ])
    .unwrap()
}

fn region_rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Region {
    Region::new(vec![rect(x0, y0, x1, y1)]).unwrap()
}

fn bore(d: f64) -> Region {
    let pts = (0..360)
        .map(|k| f64::from(k).to_radians())
        .map(|a| Point2::new(d * 0.5 * a.cos(), d * 0.5 * a.sin()))
        .collect();
    Region::new(vec![Loop::new(pts).unwrap()]).unwrap()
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
        tolerance: 0.002,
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
fn closed_mixed_perpendicular_extension_outside_g41_g40_refuses_when_near_wall() {
    // BLOCKER Job A: 10 mm bore, 6 mm mill, Wear, Arc in 1.0 ext 2.0,
    // Perpendicular out 3.0 ext 1.0 -> post-G40 uncompensated extension hits opposite wall.
    let p_bore = wear_params(6.0, Side::Inside, Lead::Arc { radius: 1.0 }, 2.0, Some(Lead::Perpendicular { length: 3.0 }), 1.0);
    let err = contour(&bore(10.0), &p_bore).expect_err("10 mm bore post-G40 ext hits wall").to_string();
    assert!(err.contains("wall clearance on the uncompensated move after G40"), "{err}");

    // Job A slot: 10 x 30 closed slot, conventional, Arc 0.25 ext 1.0, Perpendicular out 6 ext 1.
    let slot = region_rect(0.0, 0.0, 30.0, 10.0);
    let mut p_slot = wear_params(6.0, Side::Inside, Lead::Arc { radius: 0.25 }, 1.0, Some(Lead::Perpendicular { length: 6.0 }), 1.0);
    p_slot.climb = false;
    let err_out = contour(&slot, &p_slot).expect_err("10x30 slot post-G40 ext hits wall").to_string();
    assert!(err_out.contains("wall clearance on the uncompensated move after G40"), "{err_out}");

    // Mirrored Job A: Perpendicular lead-in with ext 1.0 before G41 + Arc lead-out 0.25 ext 1.0.
    let mut p_in = wear_params(6.0, Side::Inside, Lead::Perpendicular { length: 6.0 }, 1.0, Some(Lead::Arc { radius: 0.25 }), 1.0);
    p_in.climb = false;
    let err_in = contour(&slot, &p_in).expect_err("10x30 slot pre-G41 ext hits wall").to_string();
    assert!(err_in.contains("wall clearance on the uncompensated entry or lead move before G41/G42"), "{err_in}");

    // Controls: the same mixed slot with extension 0 on the Perpendicular end has no uncompensated extension -> accepted.
    p_slot.links.approach.ext_out = 0.0;
    assert!(contour(&slot, &p_slot).is_ok(), "mixed Arc+Perp with ext_out=0 is safe");
    p_in.links.approach.ext_in = 0.0;
    assert!(contour(&slot, &p_in).is_ok(), "mixed Perp+Arc with ext_in=0 is safe");
}

#[test]
fn closed_arc_entry_checks_uncompensated_descent_wall_clearance_and_bounds_limit() {
    // BLOCKER Job B: 60 x 20 closed slot, 12 mm mill, Wear, Arc lead 1.0, ext 3.0, Entry3D::Arc.
    // The G19 vertical entry arc starts at Y=14 (6 mm from Y=20 -> 0.0 mm clearance) -> refused.
    let slot20 = region_rect(0.0, 0.0, 60.0, 20.0);
    let mut p = wear_params(12.0, Side::Inside, Lead::Arc { radius: 1.0 }, 3.0, None, 3.0);
    p.bottom_z = -4.0;
    p.stepdown = 4.0;
    p.entry = Entry3D::Arc;
    p.links.approach.plunge_height = 0.0;
    let err = contour(&slot20, &p).expect_err("60x20 slot Arc entry touches opposite wall").to_string();
    assert!(err.contains("wall clearance on the uncompensated entry or lead move before G41/G42"), "{err}");

    // Control: Plunge entry on the same 60 x 20 slot clears both walls -> accepted (~0.997 mm).
    let mut p_plunge = p.clone();
    p_plunge.entry = Entry3D::Plunge;
    let ok_plunge = contour(&slot20, &p_plunge).expect("60x20 slot Plunge entry is safe");
    let (c, lim) = wear_limit(&ok_plunge.notes);
    assert_eq!(c, 1);
    assert!((0.99..=1.00).contains(&lim), "expected ~0.997 mm, got {lim}");

    // Tight-but-valid Arc entry: 60 x 20.4 slot with plunge_height = 0 -> band.center top is
    // Y=14.4 while the G19 entry arc starts at Y=14.0 (0.400 mm clear) -> accepted and limit tightens to ~0.397 mm.
    let slot204 = region_rect(0.0, 0.0, 60.0, 20.4);
    let mut p_tight = p.clone();
    p_tight.links.approach.plunge_height = 0.0;
    let ok_tight = contour(&slot204, &p_tight).expect("60x20.4 slot Arc entry stands 0.400 mm clear");
    let (ct, lim_t) = wear_limit(&ok_tight.notes);
    assert_eq!(ct, 1);
    assert!((0.380..=0.400).contains(&lim_t), "entry arc stand (~0.400 mm) must bound limit, got {lim_t}");
}

#[test]
fn closed_wear_pins_plunge_stand_cancel_stand_and_stand_bounded_limit_independently() {
    // 7.2 mm bore (r_center = 0.60 mm), 6 mm mill:
    // Arc 0.40 / ext 0.30 has stand 0.188 mm (< 0.25); Arc 0.25 / ext 0.25 has stand 0.331 mm (>= 0.25).
    let b72 = bore(7.2);
    // Kills N1: ONLY plunge is tight.
    let p_n1 = wear_params(6.0, Side::Inside, Lead::Arc { radius: 0.40 }, 0.30, Some(Lead::Arc { radius: 0.25 }), 0.25);
    let e1 = contour(&b72, &p_n1).expect_err("plunge-only tight must refuse").to_string();
    assert!(e1.contains("uncompensated plunge before G41/G42"), "{e1}");
    // Kills N2: ONLY cancel end is tight.
    let p_n2 = wear_params(6.0, Side::Inside, Lead::Arc { radius: 0.25 }, 0.25, Some(Lead::Arc { radius: 0.40 }), 0.30);
    let e2 = contour(&b72, &p_n2).expect_err("cancel-only tight must refuse").to_string();
    assert!(e2.contains("uncompensated cancel end after G40"), "{e2}");
    // Control: both ends clear -> accepted.
    let p_ok = wear_params(6.0, Side::Inside, Lead::Arc { radius: 0.25 }, 0.25, None, 0.25);
    assert!(contour(&b72, &p_ok).is_ok(), "both ends stand 0.331 mm clear");

    // Kills N6: 7.5 mm bore (r_center = 0.75 mm), Arc 0.40, ext 0.40 -> stand ~0.347 mm < 0.400 mm.
    let p_n6 = wear_params(6.0, Side::Inside, Lead::Arc { radius: 0.40 }, 0.40, None, 0.40);
    let ok_n6 = contour(&bore(7.5), &p_n6).expect("7.5 mm bore accepted");
    let (cn, ln) = wear_limit(&ok_n6.notes);
    assert_eq!(cn, 1);
    assert!((0.330..=0.355).contains(&ln), "stand (~0.347 mm) must bound wear limit, got {ln}");
}

#[test]
fn closed_wear_limit_reads_opposing_wall_free_width_and_inch_rounding_margin() {
    // SHOULD-FIX 1: two 20 x 20 squares 6.5 mm apart, Outside, 6 mm mill, Arc 1.0, ext 4.0.
    // Free air gap between center loops is 0.5 mm -> max oversize D is 0.250 mm (0.247 after inch margin).
    let two_tight = Region::new(vec![rect(0.0, 0.0, 20.0, 20.0), rect(26.5, 0.0, 46.5, 20.0)]).unwrap();
    let p = wear_params(6.0, Side::Outside, Lead::Arc { radius: 1.0 }, 4.0, None, 4.0);
    let tight = contour(&two_tight, &p).expect("two squares 6.5 mm apart");
    let (ct, lt) = wear_limit(&tight.notes);
    assert_eq!(ct, 1);
    assert!((0.240..=0.250).contains(&lt), "6.5 mm gap must bound D to <= 0.250 mm, got {lt}");

    // Control: two squares 10.0 mm apart (free width 4.0 mm -> half-gap 2.0 mm > 1.0 mm) keeps ~0.997 mm.
    let two_wide = Region::new(vec![rect(0.0, 0.0, 20.0, 20.0), rect(30.0, 0.0, 50.0, 20.0)]).unwrap();
    let wide = contour(&two_wide, &p).expect("two squares 10 mm apart");
    let (cw, lw) = wear_limit(&wide.notes);
    assert_eq!(cw, 1);
    assert!((0.99..=1.00).contains(&lw), "wide gap should keep ~0.997 mm, got {lw}");

    // NIT: 0.250 mm leads reserve the 4-decimal inch rounding margin so limit <= 0.248 mm (< 0.0098 in = 0.2489 mm).
    let p_min = wear_params(6.0, Side::Outside, Lead::Arc { radius: 0.25 }, 0.25, None, 0.25);
    let sq = contour(&region_rect(0.0, 0.0, 40.0, 40.0), &p_min).expect("0.250 mm wear leads");
    let (cm, lm) = wear_limit(&sq.notes);
    assert_eq!(cm, 1);
    assert!((0.245..=0.248).contains(&lm), "inch rounding margin must hold limit <= 0.248 mm, got {lm}");
}
