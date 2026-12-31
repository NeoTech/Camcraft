//! Open-contour short-extension wear-limit bounds (#9911): opposing-wall
//! free-width checks independent of end-wall length, and uncompensated
//! pre-G41 / post-G40 pass-move stands folding into the stated limit.
//!
//! Gate map (M4.4): covers camcraft_motion::machining2d (contour_comp_open,
//! contour_comp_wear_clear, contour_comp_wear_gap).
//! Provenance: synthetic 2D geometry fixtures.

use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::Point2;
use camcraft_motion::links::{Approach, Compensation, Links};
use camcraft_motion::machining2d::{ContourParams, Lead, Side, contour_along_sided_chain, offset_run_side};

fn pt(x: f64, y: f64) -> Point2 {
    Point2::new(x, y)
}

fn offset_climb(source: &[Point2], d: f64, tool_left: bool) -> Vec<Point2> {
    let mut ride = offset_run_side(source, d, tool_left).unwrap().unwrap();
    ride.reverse();
    ride
}

fn wear_open_params(diam: f64, lead: Lead, ext_in: f64, lead_out: Option<Lead>, ext_out: f64) -> ContourParams {
    ContourParams {
        tool_diameter: diam,
        stock_to_leave: 0.0,
        clearance_z: 10.0,
        retract_z: 5.0,
        top_z: 0.0,
        bottom_z: -2.0,
        stepdown: 2.0,
        feed: 600.0,
        plunge_feed: 150.0,
        climb: true,
        side: Side::Auto,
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

fn wear_limit(notes: &[String]) -> f64 {
    notes
        .iter()
        .find(|n| n.contains("wear compensation: leads, stands, wall gaps, and arcs hold up to"))
        .and_then(|n| n.split("hold up to ").nth(1))
        .and_then(|s| s.split(" mm").next())
        .and_then(|s| s.parse::<f64>().ok())
        .unwrap_or_else(|| panic!("missing wear-limit note in {notes:?}"))
}

#[test]
fn open_wear_pinched_waist_bounds_opposing_wall_limit_independent_of_end_wall() {
    // Kills contour_comp_wear_gap.rs:186 (open opposing walls):
    // 16 mm mouth -> 6.50 mm pinched waist -> 12 mm back chamber. Every straight move
    // is >= 5 mm long (corner-step bound >= 2.5 mm) and both leads are 1.0 mm, so ONLY
    // the open opposing-wall check bounds D to (6.50 - 6.00) / 2 = 0.250 mm (note 0.247 mm).
    let pinched = [
        pt(0.0, 0.0),
        pt(15.0, 0.0),
        pt(20.0, 4.75),
        pt(30.0, 4.75),
        pt(35.0, 2.0),
        pt(50.0, 2.0),
        pt(50.0, 14.0),
        pt(35.0, 14.0),
        pt(30.0, 11.25),
        pt(20.0, 11.25),
        pt(15.0, 16.0),
        pt(0.0, 16.0),
    ];
    let ride = offset_climb(&pinched, 3.0, true);
    let p = wear_open_params(6.0, Lead::Arc { radius: 1.0 }, 1.0, None, 1.0);
    let path = contour_along_sided_chain(&ride, None, &p).expect("pinched-waist open U-slot");
    let lim = wear_limit(&path.notes);
    assert!((0.240..=0.250).contains(&lim), "6.50 mm waist must bound open opposing-wall limit to ~0.247 mm, got {lim}");
}

#[test]
fn open_wear_uncompensated_post_g40_move_stand_bounds_limit() {
    // Kills contour_comp_wear_clear.rs:317 (open uncompensated move stand in wear limit):
    // 10.8 mm wide open U-slot, 6 mm mill (r = 3.0), Arc 1.0 ext 1.0 in + Perpendicular 3.0 ext 1.4 out.
    // G40 ends at (0, 6.0) (1.800 mm clear of top wall Y = 10.8), while the uncompensated post-G40
    // extension reaches (0, 7.4) (0.400 mm clear -> note ~0.397 mm, vs 0.997 mm without line 317).
    let slot = [pt(0.0, 0.0), pt(40.0, 0.0), pt(40.0, 10.8), pt(0.0, 10.8)];
    let ride = offset_climb(&slot, 3.0, true);
    let p = wear_open_params(6.0, Lead::Arc { radius: 1.0 }, 1.0, Some(Lead::Perpendicular { length: 3.0 }), 1.4);
    let path = contour_along_sided_chain(&ride, None, &p).expect("10.8 mm open U-slot with post-G40 ext");
    let lim = wear_limit(&path.notes);
    assert!((0.380..=0.405).contains(&lim), "uncompensated post-G40 stand (0.400 mm) must bound limit to ~0.397 mm, got {lim}");
}
