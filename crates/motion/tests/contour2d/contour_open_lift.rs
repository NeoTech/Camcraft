//! #9843: an open-run 2D Contour with Retract or Keep down links lifts
//! between levels via `contour_arc_lane::lift_plane` so the rapid across
//! clears stock standing above the retract plane (capped at clearance),
//! while stock below the retract plane keeps the retract plane.
//! Provenance: synthetic L-run matching issue #9843; no vendor material.

use camcraft_motion::geometry::{Point3, Triangle};
use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::links::{Approach, Link, Links};
use camcraft_motion::machining2d::{
    ContourParams, Lead, Side, contour_along_chain, contour_along_chain_avoid, contour_open_run_sided,
};
use camcraft_sim::verify::{AvoidItem, AvoidSpec, Cutter};

fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Region {
    Region::new(vec![Loop::new(vec![Point2::new(x0, y0), Point2::new(x1, y0), Point2::new(x1, y1), Point2::new(x0, y1)]).expect("loop")]).expect("region")
}

fn params(level: Link, stock_top: f64, plunge_height: f64, clearance_z: f64) -> ContourParams {
    ContourParams {
        tool_diameter: 10.0,
        stock_to_leave: 0.0,
        clearance_z,
        retract_z: 12.0,
        top_z: 10.0,
        bottom_z: 0.0,
        stepdown: 4.0,
        feed: 1200.0,
        plunge_feed: 200.0,
        climb: true,
        side: Side::Outside,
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
            level,
            approach: Approach { stock_top: Some(stock_top), plunge_height, ..Approach::DEFAULT },
            ..Links::PLANAR
        },
        picks: Default::default(),
        stock_footprint: None,
        stock_solid: None,
    }
}

/// Lateral rapids after the first level (where the tool returns to the run start).
fn between_level_rapids(path: &Toolpath) -> Vec<f64> {
    let mut seen_feed = false;
    let mut zs = Vec::new();
    for m in &path.moves {
        if m.kind != MoveKind::Rapid {
            seen_feed = true;
            continue;
        }
        let lateral = (m.to.x - m.from.x).hypot(m.to.y - m.from.y) > 1e-6;
        if seen_feed && lateral {
            zs.push(m.from.z.min(m.to.z));
        }
    }
    zs
}

#[test]
fn open_run_on_stock_lifts_between_levels_above_stock_and_caps_at_clearance() {
    let run = [Point2::new(-20.0, 20.0), Point2::new(20.0, 20.0), Point2::new(20.0, -20.0)];
    let stock_r = rect(-20.0, -20.0, 20.0, 20.0);
    let part_r = rect(-10.0, -10.0, 10.0, 10.0);
    let stock = |z: f64| Ok(if z <= 17.0 { Some(stock_r.clone()) } else { None });
    let part = |z: f64| Ok(if z <= 10.0 { Some(part_r.clone()) } else { None });

    for level in [Link::Retract, Link::KeepDown] {
        let p = params(level, 17.0, 2.0, 25.0);
        let path = contour_open_run_sided(&run, &p, Side::Outside, &stock, &part).expect("open stock run");
        let zs = between_level_rapids(&path);
        assert!(!zs.is_empty(), "{level:?}: expected between-level lateral rapids");
        for z in zs {
            assert!((z - 19.0).abs() < 1e-6, "{level:?}: expected Z 19.0, got Z {z}");
        }

        // Capped at clearance when stock_top + plunge_height exceeds clearance_z.
        let capped = params(level, 24.0, 2.0, 25.0);
        let path = contour_open_run_sided(&run, &capped, Side::Outside, &stock, &part).expect("capped run");
        for z in between_level_rapids(&path) {
            assert!((z - 25.0).abs() < 1e-6, "{level:?}: expected cap Z 25.0, got Z {z}");
        }

        // Control: stock under retract stays at retract_z (12.0).
        let under = params(level, 10.0, 2.0, 25.0);
        let path = contour_open_run_sided(&run, &under, Side::Outside, &stock, &part).expect("under retract");
        for z in between_level_rapids(&path) {
            assert!((z - 12.0).abs() < 1e-6, "{level:?}: expected control Z 12.0, got Z {z}");
        }
    }
}

#[test]
fn open_chain_and_avoid_walk_lift_between_levels_above_stock() {
    let run = [Point2::new(-20.0, 20.0), Point2::new(20.0, 20.0), Point2::new(20.0, -20.0)];
    let cutter = Cutter::flat(&camcraft_sim::tools::ToolGeom { radius: 5.0, nose_radius: 0.0, flute_len: 30.0, shank_radius: 5.0, shank_len: 30.0, holder_radius: 15.0, holder_len: 40.0 });
    let far_tri = Triangle::new(Point3::new(100.0, 100.0, 0.0), Point3::new(110.0, 100.0, 0.0), Point3::new(100.0, 110.0, 0.0));
    let avoid = AvoidSpec {
        items: vec![AvoidItem { label: "guard".into(), tris: vec![far_tri], edges: vec![] }],
        clearance: 1.0,
        cutter,
    };

    for level in [Link::Retract, Link::KeepDown] {
        let p = params(level, 17.0, 2.0, 25.0);
        let plain = contour_along_chain(&run, &p).expect("plain open chain");
        let zs = between_level_rapids(&plain);
        assert!(!zs.is_empty(), "plain {level:?}: expected between-level lateral rapids");
        for z in zs {
            assert!((z - 19.0).abs() < 1e-6, "plain {level:?}: expected Z 19.0, got Z {z}");
        }

        let av = contour_along_chain_avoid(&run, &p, &avoid).expect("avoid open chain");
        let zs = between_level_rapids(&av);
        assert!(!zs.is_empty(), "avoid {level:?}: expected between-level lateral rapids");
        for z in zs {
            assert!((z - 19.0).abs() < 1e-6, "avoid {level:?}: expected Z 19.0, got Z {z}");
        }

        let under = params(level, 10.0, 2.0, 25.0);
        let plain_u = contour_along_chain(&run, &under).expect("plain under");
        for z in between_level_rapids(&plain_u) {
            assert!((z - 12.0).abs() < 1e-6, "plain control {level:?}: expected Z 12.0, got Z {z}");
        }
        let av_u = contour_along_chain_avoid(&run, &under, &avoid).expect("avoid under");
        for z in between_level_rapids(&av_u) {
            assert!((z - 12.0).abs() < 1e-6, "avoid control {level:?}: expected Z 12.0, got Z {z}");
        }
    }
}
