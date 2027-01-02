//! #8946: the ladder dive of a rings Bore keeps its plunge height over stock that stands over the retract plane.
//! A Bore reads the stock over the mouth of a hole. It does not state a carried top as the 2D Pocket family does.
//!
//! Provenance: our own inputs; the feed plane over the work before a descent is general machining practice.
//!
//! Gate map: covers camcraft_motion::machining2d (descent_dive, bore).

use camcraft_motion::approach::Approach;
use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::Point2;
use camcraft_motion::links::Links;
use camcraft_motion::machining2d::{BoreHole, BoreParams, PassStart, bore_carried};

/// The top of the hole; the retract plane; the stock that stands over both.
const TOP: f64 = 0.0;
const RETRACT: f64 = 2.0;
const STOCK: f64 = 10.0;

/// Where each plunge starts.
fn plunges_from(t: &Toolpath) -> Vec<f64> {
    t.moves.iter().filter(|m| m.kind == MoveKind::Plunge).map(|m| m.from.z).collect()
}

fn links(plunge: f64) -> Links {
    Links { approach: Approach { plunge_height: plunge, center_cutting: true, ..Approach::DEFAULT }, ..Links::PLANAR }
}

#[test]
fn a_rings_bore_under_stock_over_the_retract_plane_keeps_its_plunge_height() {
    let hole = BoreHole { xy: Point2::new(0.0, 0.0), radius: 8.0, top_z: TOP, floor_z: -6.0, through: false, stepped: false };
    let p = BoreParams {
        holes: vec![hole],
        tool_diameter: 6.0,
        corner_radius: 0.0,
        stock_to_leave: 0.0,
        stepdown: 3.0,
        through_allowance: 0.0,
        clearance_z: 25.0,
        retract_z: Some(RETRACT),
        feed: 500.0,
        plunge_feed: 100.0,
        climb: true,
        tolerance: 0.01,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        strategy: Default::default(),
        links: links(0.5),
    };
    let t = bore_carried(&p, PassStart::Auto, &[Some(STOCK)]).expect("bore");
    let from = plunges_from(&t);
    assert_eq!(from.first(), Some(&(STOCK + 0.5)), "{from:?}");
}
