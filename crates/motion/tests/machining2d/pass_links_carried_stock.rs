//! #8946: the pass and level links of the 2D Pocket family cross over
//! carried stock (`approach.material_top` over the retract plane), never
//! through it, and the dive after a link keeps its plunge height over that
//! stock. Read on a height grid of what is still uncut: a rapid counts
//! when the tool's whole disc goes more than [`DEEP`] under it.
//!
//! Gate map: covers camcraft_motion::machining2d (ladder_links, descent,
//! descent_dive, start_plane, pocket_emit, pocket_avoid, circular,
//! adaptive_troch, contour_ring_link).
//!
//! Provenance: our own fixtures; the shop rule. No vendor material.

use camcraft_motion::cl::{Move, MoveKind, Toolpath};
use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::links::{Link, Links};
use camcraft_motion::machining2d::{
    CircularParams, ContourParams, CornerRelief, Lead, PassStart, PocketParams, PocketStrategy, Side, StartSide, adaptive_trochoidal, circular,
    contour, pocket, pocket_avoid, pocket_started_on,
};
use camcraft_motion::verify::{AvoidItem, AvoidSpec, Cutter, ToolGeom};

const TOP: f64 = 25.0;
const RETRACT: f64 = 27.0;
/// The stock stands 5 mm over the retract plane.
const CARRIED: f64 = 32.0;
const CLEARANCE: f64 = 35.0;
const PLUNGE_HEIGHT: f64 = 0.5;
const TOOL: f64 = 4.0;
const CELL: f64 = 0.4;
const DEEP: f64 = 0.05;

fn area(loops: &[&[(f64, f64)]]) -> Region {
    let ring = |p: &&[(f64, f64)]| Loop::new(p.iter().map(|&(x, y)| Point2::new(x, y)).collect()).expect("ring");
    Region::new(loops.iter().map(ring).collect()).expect("area")
}

/// The U of the issue: a leg of 5 mm and a leg of 18 mm.
fn u() -> Region {
    area(&[&[(-20.0, -15.0), (20.0, -15.0), (20.0, 15.0), (2.0, 15.0), (2.0, -9.0), (-15.0, -9.0), (-15.0, 15.0), (-20.0, 15.0)]])
}

/// The issue's 36 x 30 rectangle round a 10 x 10 island.
fn holed() -> Region {
    area(&[&[(-18.0, -15.0), (18.0, -15.0), (18.0, 15.0), (-18.0, 15.0)], &[(-5.0, -5.0), (-5.0, 5.0), (5.0, 5.0), (5.0, -5.0)]])
}

fn params(strategy: PocketStrategy, entry: Entry3D, link: Link, material_top: Option<f64>) -> PocketParams {
    let mut links = Links { level: link, pass: link, transition: None, ..Links::PLANAR };
    links.approach.center_cutting = true;
    links.approach.plunge_height = PLUNGE_HEIGHT;
    links.approach.material_top = material_top;
    PocketParams {
        blend_radius: None,
        links,
        tool_diameter: TOOL,
        stepover: 2.0,
        stock_to_leave: 0.0,
        clearance_z: CLEARANCE,
        retract_z: Some(RETRACT),
        top_z: TOP,
        bottom_z: 15.0,
        stepdown: 5.0,
        feed: 800.0,
        plunge_feed: 200.0,
        climb: true,
        strategy,
        entry,
        helix_radius: 1.0,
        optimal_load: 0.4,
        blend_turns: false,
    }
}

/// What stands uncut, as a height for each cell, over a block of 80 x 80.
struct Stock {
    z: Vec<f64>,
}

impl Stock {
    const N: usize = 200;

    fn new(top: f64) -> Self {
        Self { z: vec![top; Self::N * Self::N] }
    }

    /// The cells under the whole disc of the tool at `(x, y)`.
    fn disc(x: f64, y: f64) -> impl Iterator<Item = usize> {
        let half = Self::N as f64 * CELL / 2.0;
        let r = TOOL / 2.0;
        let lo = move |v: f64| (((v - r + half) / CELL).floor().max(0.0)) as usize;
        let hi = move |v: f64| ((((v + r + half) / CELL).ceil()).max(0.0) as usize).min(Self::N);
        (lo(y)..hi(y)).flat_map(move |j| (lo(x)..hi(x)).map(move |i| (i, j))).filter_map(move |(i, j)| {
            let (cx, cy) = ((i as f64 + 0.5) * CELL - half, (j as f64 + 0.5) * CELL - half);
            ((cx - x).hypot(cy - y) <= r).then_some(j * Self::N + i)
        })
    }
}

/// The points of a move, at most a quarter of a cell apart.
fn along(m: &Move) -> Vec<(f64, f64, f64)> {
    let run = (m.to.x - m.from.x).hypot(m.to.y - m.from.y);
    let len = match &m.arc {
        Some(a) => (m.from.x - a.center.x).hypot(m.from.y - a.center.y) * std::f64::consts::TAU,
        None => run,
    };
    let n = (len / (CELL * 0.25)).ceil().max(1.0) as usize;
    (0..=n)
        .map(|k| {
            let t = k as f64 / n as f64;
            let z = m.from.z + (m.to.z - m.from.z) * t;
            match &m.arc {
                Some(a) => {
                    let at = |p: camcraft_motion::geometry::Point3| (p.y - a.center.y).atan2(p.x - a.center.x);
                    let (r, s, e) = ((m.from.x - a.center.x).hypot(m.from.y - a.center.y), at(m.from), at(m.to));
                    let mut sweep = if a.ccw { e - s } else { s - e }.rem_euclid(std::f64::consts::TAU);
                    if sweep < 1e-9 {
                        sweep = std::f64::consts::TAU;
                    }
                    let q = s + if a.ccw { sweep * t } else { -sweep * t };
                    (a.center.x + r * q.cos(), a.center.y + r * q.sin(), z)
                }
                None => (m.from.x + (m.to.x - m.from.x) * t, m.from.y + (m.to.y - m.from.y) * t, z),
            }
        })
        .collect()
}

/// What the rapids of a path do to the stock.
struct Rapids {
    /// The rapids that go into uncut stock.
    n: usize,
    /// The deepest of them.
    deepest: f64,
    /// The least height over the stock where a straight drop ends above
    /// stock that no cut has touched under the whole disc.
    stop: f64,
    /// The lowest rapid with a run in XY.
    lowest: f64,
}

fn rapids(path: &Toolpath, top: f64) -> Rapids {
    let mut stock = Stock::new(top);
    let mut out = Rapids { n: 0, deepest: 0.0, stop: f64::INFINITY, lowest: f64::INFINITY };
    for m in &path.moves {
        let pts = along(m);
        if m.kind == MoveKind::Rapid {
            let deep = pts
                .iter()
                .flat_map(|&(x, y, z)| Stock::disc(x, y).map(move |c| (c, z)))
                .map(|(c, z)| stock.z[c] - z)
                .fold(0.0, f64::max);
            if deep > DEEP {
                out.n += 1;
                out.deepest = out.deepest.max(deep);
            }
            if m.from.x != m.to.x || m.from.y != m.to.y {
                out.lowest = out.lowest.min(m.from.z.min(m.to.z));
            } else if m.to.z < m.from.z && Stock::disc(m.to.x, m.to.y).all(|c| stock.z[c] >= top) {
                out.stop = out.stop.min(m.to.z - top);
            }
            continue;
        }
        for (x, y, z) in pts {
            for c in Stock::disc(x, y) {
                stock.z[c] = stock.z[c].min(z);
            }
        }
    }
    out
}

fn assert_no_rapid_in_stock(what: &str, path: &Toolpath) {
    assert_clears_stock(what, path, PLUNGE_HEIGHT);
}

/// No rapid in the stock, each link the plunge height over it, and no
/// drop that ends less than `stop` over it.
fn assert_clears_stock(what: &str, path: &Toolpath, stop: f64) {
    let r = rapids(path, CARRIED);
    assert!(r.lowest >= CARRIED + PLUNGE_HEIGHT - 1e-9, "{what}: a link crosses at Z {:.3}", r.lowest);
    assert_eq!(r.n, 0, "{what}: {} rapids go into the carried stock, the deepest {:.3} mm", r.n, r.deepest);
    assert!(r.stop >= stop - 1e-9, "{what}: a dive's rapid stops {:.3} mm over the carried stock", r.stop);
}

const ENTRIES: [Entry3D; 4] = [Entry3D::Plunge, Entry3D::Helix, Entry3D::Ramp, Entry3D::Arc];
const LINKS: [Link; 3] = [Link::Retract, Link::KeepDown, Link::Clearance];

/// The rows of the issue: a Zigzag pocket in the U. A Ramp has no room in
/// the narrow leg: the op is refused by name, as before, and as it is with
/// the retract plane set over that stock by hand.
#[test]
fn a_zigzag_pocket_never_rapids_into_carried_stock() {
    let mut posted = 0;
    for entry in ENTRIES {
        for link in LINKS {
            let p = params(PocketStrategy::Zigzag, entry, link, Some(CARRIED));
            let what = format!("Zigzag, {entry:?}, {link:?}");
            match pocket(&u(), &p) {
                Ok(path) => {
                    posted += 1;
                    assert_no_rapid_in_stock(&what, &path);
                }
                Err(e) => {
                    let by_hand = PocketParams { retract_z: Some(CARRIED + PLUNGE_HEIGHT), ..p };
                    let same = pocket(&u(), &by_hand).expect_err("the plane over the stock is refused too");
                    assert_eq!(entry, Entry3D::Ramp, "{what}: {e}");
                    assert_eq!(e.to_string(), same.to_string(), "{what}");
                }
            }
        }
    }
    assert_eq!(posted, 9, "each entry but the Ramp posts");
}

/// The 2D Offset row of the issue: rings round an island.
#[test]
fn offset_rings_never_rapid_into_carried_stock() {
    for entry in ENTRIES {
        for link in LINKS {
            let path = pocket(&holed(), &params(PocketStrategy::OffsetRings, entry, link, Some(CARRIED))).expect("offset");
            assert_no_rapid_in_stock(&format!("Offset, {entry:?}, {link:?}"), &path);
        }
    }
}

/// Circular lifts between its rings where a ring link does not hold. Its
/// Ramp starts 0.1 mm over the stock (#1807); its links do not.
#[test]
fn circular_never_rapids_into_carried_stock() {
    for entry in ENTRIES {
        for link in LINKS {
            let links = params(PocketStrategy::Zigzag, entry, link, Some(CARRIED)).links;
            let p = CircularParams {
                center: Point2::new(0.0, 0.0),
                radius: 16.232,
                bottom_z: 15.0,
                top_z: TOP,
                tool_diameter: TOOL,
                stock_to_leave: 0.0,
                stepover: 2.0,
                stepdown: 5.0,
                clearance_z: CLEARANCE,
                retract_z: Some(RETRACT),
                feed: 800.0,
                plunge_feed: 200.0,
                climb: true,
                vault: false,
                pass_start: PassStart::Auto,
                entry,
                helix_radius: 1.0,
                links,
            };
            for area in [u(), holed()] {
                let path = circular(&area, &p).expect("circular");
                let stop = if entry == Entry3D::Ramp { 0.1 } else { PLUNGE_HEIGHT };
                assert_clears_stock(&format!("Circular, {entry:?}, {link:?}"), &path, stop);
            }
        }
    }
}

/// The Trochoidal method hops between its lanes and its clean-up chains.
#[test]
fn trochoidal_lanes_never_rapid_into_carried_stock() {
    let p = params(PocketStrategy::Adaptive, Entry3D::Helix, Link::Retract, Some(CARRIED));
    let part = area(&[&[(-10.0, -6.0), (10.0, -6.0), (10.0, 6.0), (-10.0, 6.0)]]);
    let path = adaptive_trochoidal(&part, &p).expect("trochoidal");
    assert_no_rapid_in_stock("Trochoidal", &path);
}

/// A pocket that keeps clear of a clamp runs the same ladder.
#[test]
fn a_pocket_round_a_clamp_never_rapids_into_carried_stock() {
    let geom = ToolGeom {
        radius: TOOL / 2.0,
        nose_radius: 0.0,
        flute_len: 30.0,
        shank_radius: TOOL / 2.0,
        shank_len: 20.0,
        holder_radius: TOOL / 2.0,
        holder_len: 20.0,
    };
    let clamp = AvoidItem { label: "clamp".into(), tris: Vec::new(), edges: vec![([4.0, 5.0, 10.0], [4.0, 9.0, 21.0])] };
    let spec = AvoidSpec { items: vec![clamp], cutter: Cutter::flat(&geom), clearance: 0.5 };
    for strategy in [PocketStrategy::Zigzag, PocketStrategy::OffsetRings] {
        for link in LINKS {
            let path = pocket_avoid(&u(), &params(strategy, Entry3D::Plunge, link, Some(CARRIED)), &spec).expect("pocket");
            assert_no_rapid_in_stock(&format!("round a clamp, {strategy:?}, {link:?}"), &path);
        }
    }
}

/// A contour's traverses rose with #8810; its dives stop at the plunge
/// height over the carried stock too, not on the stock.
#[test]
fn a_contour_dive_stops_over_carried_stock() {
    for link in LINKS {
        let p = ContourParams {
            tool_diameter: TOOL,
            stock_to_leave: 0.0,
            clearance_z: CLEARANCE,
            retract_z: RETRACT,
            top_z: TOP,
            bottom_z: 15.0,
            stepdown: 5.0,
            feed: 800.0,
            plunge_feed: 200.0,
            climb: true,
            side: Side::Inside,
            lead: Lead::None,
            tolerance: 0.01,
            tab_count: 0,
            tab_width: 0.0,
            tab_height: 0.0,
            entry: Entry3D::Plunge,
            helix_radius: 1.0,
            blend_turns: false,
            blend_radius: None,
            links: params(PocketStrategy::Zigzag, Entry3D::Plunge, link, Some(CARRIED)).links,
            picks: Default::default(),
            stock_footprint: None,
            stock_solid: None,
        };
        let path = contour(&holed(), &p).expect("contour");
        assert!(rapids(&path, CARRIED).stop.is_finite(), "{link:?}: the case dives over uncut stock");
        assert_no_rapid_in_stock(&format!("Contour, {link:?}"), &path);
    }
}

/// An arc that has no lead room from over the carried stock still fits from
/// the retract plane, over a column that the path already cut: the tool
/// feeds down that column and the asked arc stands. No stand-in, no rapid.
#[test]
fn an_arc_that_fits_from_the_retract_plane_is_kept_over_an_open_column() {
    let part = area(&[&[
        (17.175, 0.0), (10.732, 9.005), (1.581, 8.966), (-7.319, 12.678), (-14.218, 5.175),
        (-15.813, -5.756), (-5.45, -9.44), (2.603, -14.761), (8.309, -6.972),
    ]]);
    let mut p = params(PocketStrategy::OffsetRings, Entry3D::Arc, Link::Retract, Some(34.8));
    p.links.level = Link::Clearance;
    p.links.transition = Some(Entry3D::Ramp);
    p.links.approach.plunge_height = 0.0;
    p.links.approach.feed_start = camcraft_motion::feed_start::FeedStart::AboveMaterial(1.0);
    (p.tool_diameter, p.stepover, p.helix_radius, p.blend_turns) = (3.0, 1.11, 0.75, true);
    let path = pocket(&part, &p).expect("offset");
    assert!(!path.notes.iter().any(|n| n.contains("the pass start")), "the asked arc stands: {:?}", path.notes);
    let r = rapids(&path, 34.8);
    assert_eq!(r.n, 0, "{} rapids in the stock, the deepest {:.3} mm", r.n, r.deepest);
}

/// The same where the cuts on its sides opened the column: a Ramp.
#[test]
fn a_ramp_is_kept_over_a_column_that_several_cuts_opened() {
    let part = area(&[&[
        (14.38, 0.0), (14.045, 14.045), (0.0, 19.439), (-6.524, 6.524),
        (-10.028, 0.0), (-11.925, -11.925), (0.0, -18.819), (6.655, -6.655),
    ]]);
    let mut p = params(PocketStrategy::OffsetRings, Entry3D::Ramp, Link::KeepDown, Some(34.8));
    p.links.level = Link::Auto;
    (p.tool_diameter, p.stepover, p.helix_radius, p.blend_turns) = (6.0, 3.222, 1.5, true);
    let block = area(&[&[(-60.0, -60.0), (60.0, -60.0), (60.0, 60.0), (-60.0, 60.0)]]);
    let side = StartSide { start: PassStart::Outside, stock: Some(block), around_part: false };
    let path = pocket_started_on(&part, &p, &[], &CornerRelief::default(), &side).expect("pocket");
    assert!(!path.notes.iter().any(|n| n.contains("helix entry instead")), "the asked ramp stands: {:?}", path.notes);
}

/// Where the column is not open and the entry from the raised plane does
/// not fit, the link is the one of the retract plane, move for move: the
/// operation is not refused where it was made before. That link is the old
/// one, with its rapid under the stock, and the rapid law judges it as
/// before; no link gets a rapid in the stock that had none.
#[test]
fn a_ramp_that_only_fits_from_the_retract_plane_keeps_the_old_link() {
    let part = area(&[&[
        (-7.871, -8.796), (7.871, -8.796), (7.871, 8.796), (1.944, 8.796),
        (1.944, 3.089), (-3.722, 3.089), (-3.722, 8.796), (-7.871, 8.796),
    ]]);
    let mut p = params(PocketStrategy::Zigzag, Entry3D::Ramp, Link::KeepDown, Some(34.8));
    (p.links.level, p.links.transition) = (Link::Clearance, Some(Entry3D::Ramp));
    (p.stepover, p.stepdown) = (1.688, 10.0);
    let path = pocket(&part, &p).expect("made, as with the links on the retract plane");
    assert!(!path.notes.iter().any(|n| n.contains("axial dive") || n.contains("did not fit")), "{:?}", path.notes);
    let r = rapids(&path, 34.8);
    assert_eq!((r.n, r.lowest), (2, RETRACT), "two links stay on the retract plane, the deepest {:.3} mm in the stock", r.deepest);
}

/// Stock at or under the retract plane, or none stated: the links stay on
/// the retract plane, as before.
#[test]
fn stock_under_the_retract_plane_keeps_the_links_where_they_were() {
    for (strategy, part) in [(PocketStrategy::Zigzag, u()), (PocketStrategy::OffsetRings, holed())] {
        for top in [None, Some(26.0), Some(RETRACT)] {
            let path = pocket(&part, &params(strategy, Entry3D::Plunge, Link::Retract, top)).expect("pocket");
            let z = rapids(&path, top.unwrap_or(TOP)).lowest;
            assert!((z - RETRACT).abs() < 1e-9, "{strategy:?}, stock {top:?}: the lowest link is at Z {z:.3}");
        }
    }
}
