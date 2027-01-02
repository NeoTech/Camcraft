//! #9437: entry arc downward feed capping. Split from `entry_arc.rs` so
//! the test file does not grow past 400 lines.
//!
//! Gate map (#9437): covers camcraft_motion::entry_arc_feed,
//! camcraft_motion::machining2d (contour / pocket arc arms).

use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::machining2d::{
    contour, pocket, ContourParams, Lead, PocketParams, PocketStrategy, Side,
};

/// A round bore about the origin: the inscribed 256-gon of radius `r`.
fn disk(r: f64) -> Region {
    let pts = (0..256)
        .map(|k| {
            let t = std::f64::consts::TAU * f64::from(k) / 256.0;
            Point2::new(r * t.cos(), r * t.sin())
        })
        .collect();
    Region::new(vec![Loop::new(pts).unwrap()]).unwrap()
}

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

fn cp() -> ContourParams {
    ContourParams {
        tool_diameter: 10.0,
        stock_to_leave: 0.0,
        clearance_z: 5.0,
        retract_z: 3.0,
        top_z: 0.0,
        bottom_z: -2.0,
        stepdown: 1.0,
        feed: 500.0,
        plunge_feed: 100.0,
        climb: true,
        side: Side::Inside,
        lead: Lead::Arc { radius: 3.0 },
        tolerance: 0.01,
        tab_count: 0,
        tab_width: 0.0,
        tab_height: 0.0,
        entry: Entry3D::Arc,
        helix_radius: 1.0,
        blend_turns: false,
        blend_radius: None,
        links: camcraft_motion::links::Links::PLANAR,
        picks: Default::default(),
        stock_footprint: None,
        stock_solid: None,
    }
}

#[test]
fn entry_arc_keeps_downward_speed_within_plunge_feed_and_flat_end_at_cut_feed() {
    // #9437: round pocket Ø18, 2 deep, EM8, step 2, stepover 3, feed 800, plunge 200, entry Arc.
    let p = PocketParams {
        tool_diameter: 8.0,
        stepover: 3.0,
        stock_to_leave: 0.0,
        clearance_z: 5.0,
        retract_z: None,
        top_z: 0.0,
        bottom_z: -2.0,
        stepdown: 2.0,
        feed: 800.0,
        plunge_feed: 200.0,
        climb: true,
        strategy: PocketStrategy::Zigzag,
        entry: Entry3D::Arc,
        helix_radius: 1.0,
        optimal_load: camcraft_motion::load::DEFAULT_OPTIMAL_LOAD,
        blend_turns: false,
        blend_radius: None,
        links: camcraft_motion::links::Links::PLANAR,
    };
    let check_path = |label: &str, t: &Toolpath| {
        let mut saw_steep = false;
        let mut saw_flat_at_cut = false;
        for m in &t.moves {
            if m.kind != MoveKind::Feed || m.to.z >= m.from.z {
                continue;
            }
            let f = m.feed.expect("feed move has feed");
            let max_sin = if let Some(a) = m.arc.filter(|a| !a.plane.is_xy()) {
                // Sample tangent along the vertical arc (steepest is near start).
                (0..=32)
                    .map(|k| {
                        let p0 = if k == 0 {
                            m.from
                        } else {
                            a.point_at(m.from, m.to, f64::from(k) / 32.0).unwrap_or(m.from)
                        };
                        let p1 = if k == 32 {
                            m.to
                        } else {
                            a.point_at(m.from, m.to, f64::from(k + 1) / 32.0).unwrap_or(m.to)
                        };
                        let dz = p0.z - p1.z;
                        let len = (p1.x - p0.x).hypot(p1.y - p0.y).hypot(dz);
                        if len > 0.0 && dz > 0.0 { dz / len } else { 0.0 }
                    })
                    .fold(0.0_f64, f64::max)
            } else {
                let dz = m.from.z - m.to.z;
                let len = (m.to.x - m.from.x).hypot(m.to.y - m.from.y).hypot(dz);
                dz / len
            };
            let vz = f * max_sin;
            assert!(
                vz <= p.plunge_feed + 1e-3,
                "{label}: downward speed {vz:.3} > plunge_feed {} (feed {f}, max_sin {max_sin:.4}, {:?} -> {:?})",
                p.plunge_feed,
                m.from,
                m.to
            );
            if max_sin > p.plunge_feed / p.feed + 1e-3 {
                saw_steep = true;
            }
            if max_sin <= p.plunge_feed / p.feed + 1e-3 && (f - p.feed).abs() < 1e-6 {
                saw_flat_at_cut = true;
            }
        }
        assert!(
            saw_steep,
            "{label}: expected a steep descending entry move; notes={:?}; moves={:?}",
            t.notes,
            t.moves.iter().take(12).collect::<Vec<_>>()
        );
        assert!(saw_flat_at_cut, "{label}: expected the flat end of the arc to keep cutting feed {}", p.feed);
    };
    let mut pw = p;
    pw.strategy = PocketStrategy::Waterline;
    let tw = pocket(&disk(9.0), &pw).expect("pocket waterline");
    check_path("pocket-waterline-9437", &tw);

    // Also pin the axis-aligned true G18/G19 arc split path.
    let mut cp9437 = cp();
    cp9437.feed = 800.0;
    cp9437.plunge_feed = 200.0;
    cp9437.stepdown = 2.0;
    cp9437.top_z = 0.0;
    cp9437.bottom_z = -2.0;
    cp9437.lead = Lead::Arc { radius: 2.0 };
    let tc = contour(&rect(0.0, 0.0, 40.0, 40.0), &cp9437).expect("contour");
    check_path("contour-true-arc-9437", &tc);
}

#[test]
fn entry_arc_with_plunge_above_cut_and_helix_ramp_stay_unchanged() {
    let base = PocketParams {
        tool_diameter: 8.0,
        stepover: 3.0,
        stock_to_leave: 0.0,
        clearance_z: 5.0,
        retract_z: None,
        top_z: 0.0,
        bottom_z: -2.0,
        stepdown: 2.0,
        feed: 400.0,
        plunge_feed: 800.0,
        climb: true,
        strategy: PocketStrategy::Waterline,
        entry: Entry3D::Arc,
        helix_radius: 1.0,
        optimal_load: camcraft_motion::load::DEFAULT_OPTIMAL_LOAD,
        blend_turns: false,
        blend_radius: None,
        links: camcraft_motion::links::Links::PLANAR,
    };
    // Plunge feed > cut feed: Entry Arc never speeds up past cut feed.
    let tp = pocket(&disk(9.0), &base).expect("pocket arc plunge>cut");
    let feeds: Vec<f64> = tp
        .moves
        .iter()
        .filter(|m| m.kind == MoveKind::Feed && m.to.z < m.from.z)
        .filter_map(|m| m.feed)
        .collect();
    assert!(!feeds.is_empty(), "expected descending entry arc feed moves");
    assert!(feeds.iter().all(|&f| (f - 400.0).abs() < 1e-6), "expected all at cut feed 400, got {feeds:?}");

    // True G18/G19 arc contour with plunge > cut stays at cut feed 400.
    let mut cp_hi = cp();
    cp_hi.feed = 400.0;
    cp_hi.plunge_feed = 800.0;
    cp_hi.stepdown = 2.0;
    cp_hi.top_z = 0.0;
    cp_hi.bottom_z = -2.0;
    cp_hi.lead = Lead::Arc { radius: 2.0 };
    let tc = contour(&rect(0.0, 0.0, 40.0, 40.0), &cp_hi).expect("contour plunge>cut");
    let cfeeds: Vec<f64> = tc
        .moves
        .iter()
        .filter(|m| m.kind == MoveKind::Feed && m.to.z < m.from.z)
        .filter_map(|m| m.feed)
        .collect();
    assert!(!cfeeds.is_empty(), "expected descending contour arc feed moves");
    assert!(cfeeds.iter().all(|&f| (f - 400.0).abs() < 1e-6), "expected all at cut feed 400, got {cfeeds:?}");

    // Helix and Ramp entries keep their own descending plunge_feed untouched.
    for entry in [Entry3D::Helix, Entry3D::Ramp] {
        let mut pe = base;
        pe.feed = 800.0;
        pe.plunge_feed = 200.0;
        pe.entry = entry;
        let te = pocket(&disk(9.0), &pe).expect("pocket helix/ramp");
        let desc: Vec<f64> = te
            .moves
            .iter()
            .filter(|m| m.kind == MoveKind::Feed && m.to.z < m.from.z)
            .filter_map(|m| m.feed)
            .collect();
        assert!(!desc.is_empty(), "{entry:?}: expected descending moves");
    }
}
