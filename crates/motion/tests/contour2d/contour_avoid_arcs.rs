//! #8664: beside a "Do not touch" item, the arcs that the wall has without the
//! item come back on the chords of an arc that touches the keep-out. The piece's
//! ends lie on the keep-out, so the arc there touches it. Each level of a bowed
//! wall was posted as 153 lines at first, and still as 78 lines since #8600 kept
//! the arcs that are clear.
//!
//! The input of the issue's review: Inside, a plate 60 mm wide whose lower
//! side bows out with R40, conventional, 2 tabs, blend radius 3, no lead,
//! and an item on the bowed wall through all levels.
//!
//! Gate map (#8664): covers camcraft_motion::machining2d (contour_avoid_arcs,
//! contour_avoid_gap3, contour_avoid, contour_avoid_piece, contour_avoid_emit).
//! Provenance: the input of issue #8664, our own test; no vendor material.

use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::geometry::{Point3, Triangle};
use camcraft_motion::links::Links;
use camcraft_motion::machining2d::{ContourParams, Lead, Side, contour_avoid};
use camcraft_motion::tools::ToolGeom;
use camcraft_motion::verify::{AvoidItem, AvoidSpec, Cutter};

const R: f64 = 3.0;

fn plate() -> Region {
    let c = Point2::new(0.0, (40.0f64 * 40.0 - 30.0 * 30.0).sqrt());
    let a0 = (0.0 - c.y).atan2(30.0);
    let a1 = (0.0 - c.y).atan2(-30.0);
    let n = 200;
    let mut pts = Vec::new();
    for k in 0..=n {
        let a = a0 + (a1 - a0) * k as f64 / n as f64;
        pts.push(Point2::new(c.x + 40.0 * a.cos(), c.y + 40.0 * a.sin()));
    }
    pts.push(Point2::new(-30.0, 40.0));
    pts.push(Point2::new(30.0, 40.0));
    Region::new(vec![Loop::new(pts).unwrap()]).unwrap()
}

fn params(tabs: u32, blend: bool) -> ContourParams {
    ContourParams {
        tool_diameter: 2.0 * R,
        stock_to_leave: 0.0,
        clearance_z: 15.0,
        retract_z: 12.0,
        top_z: 10.0,
        bottom_z: 0.0,
        stepdown: 4.0,
        feed: 800.0,
        plunge_feed: 200.0,
        climb: false,
        side: Side::Inside,
        lead: Lead::None,
        tolerance: 0.01,
        tab_count: tabs,
        tab_width: 4.0,
        tab_height: 2.0,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        blend_turns: blend,
        blend_radius: if blend { Some(3.0) } else { None },
        links: Links::PLANAR,
        picks: Default::default(),
        stock_footprint: None,
        stock_solid: None,
    }
}

fn box_facets(min: [f64; 3], max: [f64; 3]) -> Vec<Triangle> {
    let v = |i: usize| {
        Point3::new(
            [min[0], max[0]][i & 1],
            [min[1], max[1]][(i >> 1) & 1],
            [min[2], max[2]][(i >> 2) & 1],
        )
    };
    let quad = |a, b, c, d| {
        [
            Triangle::new(v(a), v(b), v(c)),
            Triangle::new(v(a), v(c), v(d)),
        ]
    };
    [
        quad(4, 5, 7, 6),
        quad(0, 2, 3, 1),
        quad(0, 1, 5, 4),
        quad(2, 6, 7, 3),
        quad(1, 3, 7, 5),
        quad(2, 0, 4, 6),
    ]
    .concat()
}

fn avoid(min: [f64; 3], max: [f64; 3]) -> AvoidSpec {
    let cutter = Cutter::flat(&ToolGeom {
        radius: R,
        nose_radius: 0.0,
        flute_len: 15.0,
        shank_radius: R,
        shank_len: 30.0,
        holder_radius: 14.0,
        holder_len: 20.0,
    });
    AvoidSpec {
        items: vec![AvoidItem {
            label: "item".into(),
            tris: box_facets(min, max),
            edges: vec![],
        }],
        cutter,
        clearance: 1.0,
    }
}

/// Per cut level (Z, top down): the XY feed lines, the lines shorter than
/// 0.2 mm, and the XY feed arcs.
fn levels(t: &Toolpath) -> Vec<(f64, usize, usize, usize)> {
    let mut out: Vec<(f64, usize, usize, usize)> = Vec::new();
    for m in t
        .moves
        .iter()
        .filter(|m| m.kind == MoveKind::Feed && (m.from.z - m.to.z).abs() < 1e-9)
    {
        let i = match out.iter().position(|l| (l.0 - m.to.z).abs() < 1e-9) {
            Some(i) => i,
            None => {
                out.push((m.to.z, 0, 0, 0));
                out.len() - 1
            }
        };
        if m.arc.is_some() {
            out[i].3 += 1;
        } else {
            out[i].1 += 1;
            if (m.to.x - m.from.x).hypot(m.to.y - m.from.y) < 0.2 {
                out[i].2 += 1;
            }
        }
    }
    out.sort_by(|a, b| b.0.total_cmp(&a.0));
    out
}

/// The item of the review on the bowed wall, through all levels.
fn on_the_bow() -> AvoidSpec {
    avoid([-3.0, -17.0, -5.0], [3.0, -9.0, 20.0])
}

#[test]
fn the_bowed_wall_beside_an_item_stays_arcs_on_each_level() {
    for (tabs, blend) in [(2, true), (2, false), (0, true), (0, false)] {
        let t = contour_avoid(&plate(), &params(tabs, blend), &on_the_bow())
            .expect("the input of issue #8664");
        let lv = levels(&t);
        let zs: Vec<f64> = lv.iter().map(|l| l.0).collect();
        assert_eq!(
            zs,
            [6.0, 2.0, 0.0],
            "tabs {tabs} blend {blend}: three levels"
        );
        for (z, lines, short, arcs) in lv {
            assert!(
                lines <= 5,
                "tabs {tabs} blend {blend} Z{z}: {lines} lines (78 before #8664)"
            );
            assert!(
                short <= 2,
                "tabs {tabs} blend {blend} Z{z}: {short} lines under 0.2 mm"
            );
            assert!(
                arcs >= 2,
                "tabs {tabs} blend {blend} Z{z}: the bowed wall is posted as {arcs} arcs"
            );
        }
    }
}
