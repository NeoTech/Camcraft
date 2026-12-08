//! #6138: a lower level's ramp or helix entry of a 2D Contour or a 2D
//! Pocket rapids down no nearer than the plunge height to the floor of the
//! level above; the rest of the way down is a feed (the 2D twin of #3671).
//!
//! Gate map (#6138): covers camcraft_motion::machining2d (descent,
//! contour_wall_ramp).

use camcraft_motion::cl::{Move, MoveKind, Toolpath};
use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::links::{Link, Links};
use camcraft_motion::machining2d::{contour, pocket, ContourParams, Lead, PocketParams, PocketStrategy, Side};

const CLEAR: f64 = 5.0;
const HOP: f64 = 2.0;

fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Region {
    Region::new(vec![Loop::new(vec![
        Point2::new(x0, y0),
        Point2::new(x1, y0),
        Point2::new(x1, y1),
        Point2::new(x0, y1),
    ])
    .unwrap()])
    .unwrap()
}

/// The moves from the last planar cut of one level to the first planar
/// cut of the next (deeper) one: `(above, below, moves)`.
fn transitions(t: &Toolpath) -> Vec<(f64, f64, Vec<Move>)> {
    let planar = |m: &Move| m.kind == MoveKind::Feed && m.from.z == m.to.z && m.to.z < CLEAR - 1e-9;
    let mut out = Vec::new();
    let mut level: Option<f64> = None;
    let mut between: Vec<Move> = Vec::new();
    for m in &t.moves {
        if planar(m) {
            if let Some(z) = level.filter(|z| m.to.z < z - 1e-9) {
                out.push((z, m.to.z, std::mem::take(&mut between)));
            }
            between.clear();
            level = Some(m.to.z);
        } else {
            between.push(*m);
        }
    }
    out
}

/// Every lower level's descent: each rapid that moves down ends at least
/// the plunge height above the floor of the level above (or stays at the
/// link plane it came from), and the descent to the new floor is a feed.
fn assert_clear_entries(t: &Toolpath, what: &str, levels: usize) {
    let ph = Links::PLANAR.approach.plunge_height;
    let tr = transitions(t);
    assert_eq!(tr.len(), levels, "{what}: level changes: {:?}", t.notes);
    for (above, below, ms) in &tr {
        for m in ms.iter().filter(|m| m.kind == MoveKind::Rapid && m.to.z < m.from.z - 1e-9) {
            assert!(
                m.to.z >= above + ph - 1e-6,
                "{what}: {above} -> {below}: rapid down to Z {:.3}, nearer than the plunge height {ph} to the floor above: {ms:?}",
                m.to.z
            );
        }
        let low = ms.iter().filter(|m| m.kind == MoveKind::Rapid).map(|m| m.to.z).fold(f64::INFINITY, f64::min);
        assert!(low > *below, "{what}: no rapid reaches the new floor {below}");
        assert!(
            ms.iter().any(|m| m.kind != MoveKind::Rapid && m.to.z < m.from.z - 1e-9),
            "{what}: {above} -> {below} descends by a feed: {ms:?}"
        );
    }
}

fn wall(links: Links) -> ContourParams {
    ContourParams {
        tool_diameter: 6.0,
        stock_to_leave: 0.0,
        clearance_z: CLEAR,
        retract_z: HOP,
        top_z: 0.0,
        bottom_z: -6.0,
        stepdown: 2.0,
        feed: 500.0,
        plunge_feed: 100.0,
        climb: true,
        side: Side::Outside,
        lead: Lead::Arc { radius: 2.0 },
        tolerance: 0.01,
        tab_count: 0,
        tab_width: 0.0,
        tab_height: 0.0,
        entry: Entry3D::Ramp,
        helix_radius: 1.0,
        blend_turns: false,
        blend_radius: None,
        links,
        picks: Default::default(),
        stock_footprint: None,
    }
}

fn pp(entry: Entry3D, links: Links) -> PocketParams {
    PocketParams {
        blend_radius: None,
        tool_diameter: 6.0,
        stepover: 3.0,
        stock_to_leave: 0.0,
        clearance_z: CLEAR,
        top_z: 0.0,
        bottom_z: -6.0,
        stepdown: 2.0,
        feed: 500.0,
        plunge_feed: 100.0,
        climb: true,
        strategy: PocketStrategy::Waterline,
        retract_z: Some(HOP),
        entry,
        helix_radius: 2.0,
        optimal_load: camcraft_motion::load::DEFAULT_OPTIMAL_LOAD,
        blend_turns: false,
        links,
    }
}

#[test]
fn contour_ramp_lower_level_rapids_to_plunge_height_above_the_floor() {
    let r = rect(10.0, 10.0, 50.0, 40.0);
    for level in [Link::Clearance, Link::Retract] {
        let t = contour(&r, &wall(Links { level, ..Links::PLANAR })).expect("contour");
        assert_clear_entries(&t, &format!("contour ramp, {level:?}"), 2);
    }
}

#[test]
fn pocket_ramp_lower_level_rapids_to_plunge_height_above_the_floor() {
    let r = rect(0.0, 0.0, 60.0, 40.0);
    for level in [Link::Clearance, Link::Retract] {
        let t = pocket(&r, &pp(Entry3D::Ramp, Links { level, ..Links::PLANAR })).expect("pocket");
        assert_clear_entries(&t, &format!("pocket ramp, {level:?}"), 2);
    }
}

#[test]
fn pocket_helix_lower_level_rapids_to_plunge_height_above_the_floor() {
    let r = rect(0.0, 0.0, 60.0, 40.0);
    for level in [Link::Clearance, Link::Retract] {
        let t = pocket(&r, &pp(Entry3D::Helix, Links { level, ..Links::PLANAR })).expect("pocket");
        assert_clear_entries(&t, &format!("pocket helix, {level:?}"), 2);
    }
}
