//! #8946: the dive of a 2D Contour after a ring-to-ring traverse keeps its plunge height over material that stands over the
//! retract plane. The traverse was raised over that material (#8810), but the plane of the rapid down was still the retract
//! plane, so the rapid ended on the material and the plunge height was lost. With no material over the retract plane the rapid
//! ends where it ended before.
//!
//! No rapid goes through stock and no plunge starts in it, judged by what the moves before have left under the whole disc of
//! the tool. The KeepDown row has the retract level link: with a keep-down level link the rings are cut one by one, and no
//! ring-to-ring dive is made.
//!
//! Provenance: our own inputs; the feed plane over the work before a descent is general machining practice (the R plane of the
//! public RS-274 / ISO 6983 canned cycles).
//!
//! Gate map: covers camcraft_motion::machining2d (contour_ring_link).

use camcraft_motion::approach::Approach;
use camcraft_motion::cl::{Move, MoveKind, Toolpath};
use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::links::{Link, Links};
use camcraft_motion::machining2d::{ContourParams, Lead, Side, contour};

/// The Top of the cut; the retract plane; the material that stands over both; the plunge height.
const TOP: f64 = 0.0;
const RETRACT: f64 = 2.0;
const CARRIED: f64 = 10.0;
const PLUNGE: f64 = 0.5;

/// Who states the material that stands over the Top: nobody, the application (an upright frame), or the stock cap of a tilted
/// frame (#9114).
#[derive(Clone, Copy, Debug)]
enum Over {
    None,
    Carried,
    Cap,
}

fn squares() -> Region {
    let sq = |x: f64| Loop::new([(0.0, 0.0), (30.0, 0.0), (30.0, 30.0), (0.0, 30.0)].map(|(a, b)| Point2::new(x + a, b)).to_vec()).expect("loop");
    Region::new(vec![sq(0.0), sq(50.0)]).expect("region")
}

/// The level link and the pass link of each row.
const LINKS: [(Link, Link); 4] = [(Link::Retract, Link::Retract), (Link::Retract, Link::KeepDown), (Link::Retract, Link::Clearance), (Link::Clearance, Link::Clearance)];

fn path(over: Over, links: (Link, Link), clearance: f64) -> Toolpath {
    path_with(over, links, clearance, PLUNGE)
}

fn path_with(over: Over, (level, pass): (Link, Link), clearance: f64, plunge_height: f64) -> Toolpath {
    let approach = Approach {
        stock_top: matches!(over, Over::Carried | Over::Cap).then_some(CARRIED),
        material_top: matches!(over, Over::Carried).then_some(CARRIED),
        rapid_at_stock_cap: matches!(over, Over::Cap),
        plunge_height,
        center_cutting: true,
        ..Approach::DEFAULT
    };
    let p = ContourParams {
        tool_diameter: 6.0,
        stock_to_leave: 0.0,
        clearance_z: clearance,
        retract_z: RETRACT,
        top_z: TOP,
        bottom_z: -6.0,
        stepdown: 3.0,
        feed: 500.0,
        plunge_feed: 100.0,
        climb: true,
        side: Side::Outside,
        lead: Lead::Linear { length: 1.5 },
        tolerance: 0.01,
        tab_count: 0,
        tab_width: 0.0,
        tab_height: 0.0,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        blend_turns: false,
        blend_radius: None,
        links: Links { level, pass, transition: None, approach, ..Links::PLANAR },
        picks: Default::default(),
        stock_footprint: None,
        stock_solid: None,
    };
    contour(&squares(), &p).expect("contour")
}

/// The stock that the moves have left, in cells of 0.2 mm: at the start the stock stands at [`CARRIED`] everywhere.
struct Left {
    z: Vec<f64>,
}

impl Left {
    const CELL: f64 = 0.2;
    const ORIGIN: f64 = -15.0;
    const WIDE: usize = 560;
    const DEEP: usize = 300;
    /// The radius of the tool.
    const R: f64 = 3.0;

    fn disc(x: f64, y: f64, r: f64) -> impl Iterator<Item = usize> {
        let cell = |v: f64, n: usize| (((v - Self::ORIGIN) / Self::CELL).max(0.0) as usize).min(n - 1);
        let centre = |i: usize| Self::ORIGIN + (i as f64 + 0.5) * Self::CELL;
        (cell(y - r, Self::DEEP)..=cell(y + r, Self::DEEP))
            .flat_map(move |j| (cell(x - r, Self::WIDE)..=cell(x + r, Self::WIDE)).map(move |i| (i, j)))
            .filter(move |&(i, j)| (centre(i) - x).hypot(centre(j) - y) <= r)
            .map(|(i, j)| j * Self::WIDE + i)
    }

    /// The highest stock under the disc of the tool, the rim left out by one cell and a half.
    fn under(&self, x: f64, y: f64) -> f64 {
        Self::disc(x, y, Self::R - 1.5 * Self::CELL).map(|c| self.z[c]).fold(f64::MIN, f64::max)
    }

    fn cut(&mut self, x: f64, y: f64, z: f64) {
        for c in Self::disc(x, y, Self::R) {
            self.z[c] = self.z[c].min(z);
        }
    }
}

/// Points along a move, 0.2 mm apart: an arc turns about its centre.
fn points(m: &Move) -> Vec<(f64, f64, f64)> {
    let (a, b) = (m.from, m.to);
    let arc = m.arc.as_ref().map(|c| {
        let angle = |x: f64, y: f64| (y - c.center.y).atan2(x - c.center.x);
        let turn = if c.ccw { angle(b.x, b.y) - angle(a.x, a.y) } else { angle(a.x, a.y) - angle(b.x, b.y) };
        let turn = if turn <= 1e-9 { turn + std::f64::consts::TAU } else { turn };
        (c.center, angle(a.x, a.y), if c.ccw { turn } else { -turn }, (a.x - c.center.x).hypot(a.y - c.center.y))
    });
    let len = arc.map_or((b.x - a.x).hypot(b.y - a.y), |(_, _, turn, r)| turn.abs() * r).max((b.z - a.z).abs());
    let n = (len / Left::CELL).ceil().max(1.0) as usize;
    (0..=n)
        .map(|i| {
            let t = i as f64 / n as f64;
            let (x, y) = arc.map_or((a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t), |(c, from, turn, r)| (c.x + r * (from + turn * t).cos(), c.y + r * (from + turn * t).sin()));
            (x, y, a.z + (b.z - a.z) * t)
        })
        .collect()
}

/// No rapid goes through stock that stands, and no plunge starts in it.
fn assert_in_air(t: &Toolpath, what: &str) {
    let mut left = Left { z: vec![CARRIED; Left::WIDE * Left::DEEP] };
    for (i, m) in t.moves.iter().enumerate() {
        if m.kind == MoveKind::Rapid {
            for (x, y, z) in points(m) {
                let top = left.under(x, y);
                assert!(z > top - 1e-6, "{what}: rapid {i} at ({x:.2}, {y:.2}, {z:.2}) is in the stock, which stands at {top:.2}");
            }
            continue;
        }
        if m.kind == MoveKind::Plunge {
            let top = left.under(m.from.x, m.from.y);
            assert!(m.from.z > top - 1e-6, "{what}: plunge {i} starts at {:.2}, in the stock, which stands at {top:.2}", m.from.z);
        }
        for (x, y, z) in points(m) {
            left.cut(x, y, z);
        }
    }
}

/// The Z where each rapid straight down ends: the tool starts each plunge there, or goes on down by feed.
fn stops(t: &Toolpath) -> Vec<f64> {
    t.moves
        .iter()
        .filter(|m| m.kind == MoveKind::Rapid && m.from.x == m.to.x && m.from.y == m.to.y && m.to.z < m.from.z)
        .map(|m| m.to.z)
        .collect()
}

/// The Z where each plunge starts.
fn plunges_from(t: &Toolpath) -> Vec<f64> {
    t.moves.iter().filter(|m| m.kind == MoveKind::Plunge).map(|m| m.from.z).collect()
}

/// No rapid down ends, and no plunge starts, on the material or less than `height` over it; one plunge starts `height` over it.
fn assert_keeps(t: &Toolpath, height: f64, what: &str) {
    let (low, from) = (stops(t), plunges_from(t));
    let short = |z: &&f64| **z > CARRIED - 1e-9 && **z < CARRIED + height - 1e-9;
    assert!(!low.iter().any(|z| short(&z)), "{what}: a rapid ends at {low:?}");
    assert!(!from.iter().any(|z| short(&z)), "{what}: a plunge starts at {from:?}");
    assert!(from.iter().any(|z| (z - (CARRIED + height)).abs() < 1e-9), "{what}: no plunge starts over the material: {from:?}");
}

#[test]
fn a_dive_after_a_traverse_keeps_its_plunge_height_over_material_over_the_retract_plane() {
    for over in [Over::Carried, Over::Cap] {
        for links in LINKS {
            assert_keeps(&path(over, links, 25.0), PLUNGE, &format!("{over:?}/{links:?}"));
        }
    }
}

/// With no plunge height too: the rapid across goes over the stock, in an upright frame and in a tilted one.
#[test]
fn no_rapid_goes_through_the_stock_and_no_plunge_starts_in_it() {
    for over in [Over::Carried, Over::Cap] {
        for links in LINKS {
            for height in [PLUNGE, 0.0] {
                assert_in_air(&path_with(over, links, 25.0, height), &format!("{over:?}/{links:?}/{height}"));
            }
        }
    }
}

#[test]
fn a_clearance_plane_inside_the_plunge_height_caps_the_stop_there() {
    for over in [Over::Carried, Over::Cap] {
        assert_keeps(&path(over, (Link::Retract, Link::Retract), CARRIED + 0.2), 0.2, &format!("{over:?}"));
    }
}

#[test]
fn with_no_material_over_the_retract_plane_the_stop_does_not_move() {
    for links in LINKS {
        let low = stops(&path(Over::None, links, 25.0));
        assert!(!low.is_empty() && low.iter().all(|z| (*z - (TOP + PLUNGE)).abs() < 1e-9), "{links:?}: {low:?}");
    }
}
