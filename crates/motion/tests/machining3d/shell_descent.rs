//! #10235: an offset shell goes down into standing stock at the ramp angle,
//! between two rings and inside one. The judge is a height map of its own:
//! it cuts the path out of a block, cell by cell, and reads what still stands
//! under the tool where a feed goes down.
//!
//! Provenance: the issue's own pocket (99.7 x 66.4 mm, 10.2 mm deep) and
//! hand-built slanted pockets; the map is plain column geometry.
//!
//! Gate map: covers camcraft_motion::machining3d.

use camcraft_motion::approach::refusal;
use camcraft_motion::cl::{Move, MoveKind, Toolpath};
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::geometry::{Point3, Triangle};
use camcraft_motion::links::{Link, Links};
use camcraft_motion::machining2d::{PassStart, PocketStrategy};
use camcraft_motion::machining3d::{Entry3D, Pocket3DParams, SHELL_PLUNGED, pocket3d, pocket3d_offset};

const TOP: f64 = 14.2;
const FLOOR: f64 = 4.0;
const HALF: (f64, f64) = (62.0, 45.2);

fn quad(v: [Point3; 4]) -> [Triangle; 2] {
    [Triangle::new(v[0], v[1], v[2]), Triangle::new(v[0], v[2], v[3])]
}

fn ring(x: f64, y: f64, z: f64) -> [Point3; 4] {
    [(-x, -y), (x, -y), (x, y), (-x, y)].map(|(x, y)| Point3::new(x, y, z))
}

/// The band between two rings of four corners.
fn band(a: [Point3; 4], b: [Point3; 4]) -> Vec<Triangle> {
    (0..4).flat_map(|k| quad([a[k], a[(k + 1) % 4], b[(k + 1) % 4], b[k]])).collect()
}

/// A block with a pocket whose walls lean out by `lean` mm from the floor to
/// the top, and with a boss of that lean in the middle of it.
fn part(lean: f64, boss: bool) -> Vec<Triangle> {
    let (x, y) = (49.85, 33.2);
    let mut t = band(ring(HALF.0, HALF.1, TOP), ring(x, y, TOP));
    t.extend(band(ring(HALF.0, HALF.1, 0.0), ring(HALF.0, HALF.1, TOP)));
    let bottom = ring(HALF.0, HALF.1, 0.0);
    t.extend(quad([bottom[0], bottom[3], bottom[2], bottom[1]]));
    t.extend(band(ring(x, y, TOP), ring(x - lean, y - lean, FLOOR)));
    if boss {
        t.extend(band(ring(x - lean, y - lean, FLOOR), ring(9.0 + lean, 6.0 + lean, FLOOR)));
        t.extend(band(ring(9.0 + lean, 6.0 + lean, FLOOR), ring(9.0, 6.0, 9.0)));
        t.extend(quad(ring(9.0, 6.0, 9.0)));
    } else {
        t.extend(quad(ring(x - lean, y - lean, FLOOR)));
    }
    t
}

fn footprint() -> Region {
    let c = ring(HALF.0, HALF.1, 0.0).map(|q| Point2::new(q.x, q.y));
    Region::new(vec![Loop::new(c.to_vec()).expect("loop")]).expect("region")
}

/// The settings of the issue's job.
fn params() -> Pocket3DParams {
    let mut links = Links { level: Link::Retract, ..Links::ROUGH3D };
    links.approach.plunge_height = 0.0;
    Pocket3DParams {
        pass_start: PassStart::Outside,
        tool_diameter: 6.0,
        stepover: 3.6,
        stock_to_leave: 0.0,
        clearance_z: 34.2,
        top_z: TOP,
        bottom_z: FLOOR,
        stepdown: 2.5,
        feed: 800.0,
        plunge_feed: 200.0,
        climb: true,
        strategy: PocketStrategy::OffsetRings,
        retract_z: None,
        entry: Entry3D::Helix,
        helix_radius: 1.0,
        optimal_load: 0.361_666_666_666_666_64,
        links,
    }
}

/// The stock as columns of 0.4 mm.
struct Map {
    n: (usize, usize),
    h: Vec<f64>,
}

const CELL: f64 = 0.4;

impl Map {
    fn new() -> Self {
        let n = ((2.0 * HALF.0 / CELL).ceil() as usize, (2.0 * HALF.1 / CELL).ceil() as usize);
        Map { n, h: vec![TOP; n.0 * n.1] }
    }

    /// Each column under a flat tool of radius `r` at `q`.
    fn under(&mut self, q: Point3, r: f64, mut f: impl FnMut(&mut f64)) {
        let (cx, cy) = (q.x + HALF.0, q.y + HALF.1);
        let span = |c: f64, n: usize| (((c - r) / CELL).floor().max(0.0) as usize, (((c + r) / CELL).ceil().max(0.0) as usize).min(n));
        let ((x0, x1), (y0, y1)) = (span(cx, self.n.0), span(cy, self.n.1));
        for iy in y0..y1 {
            for ix in x0..x1 {
                let d = ((ix as f64 + 0.5) * CELL - cx).hypot((iy as f64 + 0.5) * CELL - cy);
                if d <= r {
                    f(&mut self.h[iy * self.n.0 + ix]);
                }
            }
        }
    }

    /// Cut `m` out. How much stood in its way, at most, well inside the disc.
    fn cut(&mut self, m: &Move, r: f64) -> f64 {
        let mut met = 0.0_f64;
        for (a, e) in m.segments3(0.01) {
            let n = ((e.x - a.x).hypot(e.y - a.y).max((e.z - a.z).abs()) / 0.2).ceil().max(1.0) as usize;
            for i in 0..=n {
                let t = i as f64 / n as f64;
                let q = Point3::new(a.x + (e.x - a.x) * t, a.y + (e.y - a.y) * t, a.z + (e.z - a.z) * t);
                self.under(q, r - CELL, |h| met = met.max(*h - q.z));
                self.under(q, r, |h| *h = h.min(q.z));
            }
        }
        met
    }
}

/// The feeds into stock steeper than `deg` (slanted ones, straight ones).
fn dives(t: &Toolpath, deg: f64) -> (Vec<Move>, Vec<Move>) {
    let (mut map, mut slant, mut straight) = (Map::new(), Vec::new(), Vec::new());
    for m in t.moves.iter().filter(|m| m.kind != MoveKind::Rapid) {
        let run = (m.to.x - m.from.x).hypot(m.to.y - m.from.y);
        let steep = m.arc.is_none() && (m.from.z - m.to.z).atan2(run).to_degrees() > deg + 1e-6;
        if map.cut(m, 3.0) > 0.05 && steep {
            if run > 1e-6 { slant.push(*m) } else { straight.push(*m) }
        }
    }
    (slant, straight)
}

fn shell(facets: &[Triangle], p: &Pocket3DParams) -> Toolpath {
    let t = pocket3d_offset(facets, &footprint(), p).expect("shell");
    assert!(t.is_chained() && t.all_finite());
    assert_eq!(refusal(&t), None);
    t
}

#[test]
fn the_issues_pocket_holds_the_ramp_angle_between_its_rings() {
    let t = shell(&part(0.0, false), &params());
    let (slant, _) = dives(&t, 3.0);
    assert!(slant.is_empty(), "{} dives, first {:?}", slant.len(), slant.first());
    // The place of the issue: from Z 11.7 on it went down to Z 9.2 in 1.5 mm.
    let there = |m: &&Move| (m.to.x - 43.595).hypot(m.to.y + 26.945) < 0.01 && m.kind == MoveKind::Feed;
    assert!(t.moves.iter().any(|m| there(&m) && (m.to.z - 9.2).abs() < 1e-6), "the ring is still cut to its tip there");
}

#[test]
fn slanted_pockets_and_a_boss_hold_the_angle_on_each_entry() {
    for (lean, boss) in [(3.0, false), (6.0, true), (0.0, true)] {
        for (entry, angle, limit) in [(Entry3D::Helix, 0.0, 3.0), (Entry3D::Ramp, 8.0, 8.0), (Entry3D::Plunge, 0.0, 3.0)] {
            let mut p = params();
            p.entry = entry;
            p.links.approach.ramp_angle = angle;
            let t = shell(&part(lean, boss), &p);
            let (slant, straight) = dives(&t, limit);
            let tag = format!("lean {lean}, boss {boss}, {entry:?} at {angle}");
            assert!(slant.is_empty(), "{tag}: {} dives, first {:?}", slant.len(), slant.first());
            let named = t.notes.iter().any(|n| n == SHELL_PLUNGED || n.contains("plunged there") || n.contains("dive"));
            assert!(straight.is_empty() || named || entry == Entry3D::Plunge, "{tag}: a dive with no word: {:?}", straight.first());
        }
    }
}

#[test]
fn the_shell_leaves_no_more_stock_than_its_tips_ask() {
    // Every ring of the plain ladder's plan is walked: over each vertex of
    // the plain path the shell cuts at least as deep as that path did.
    let (f, p) = (part(3.0, true), params());
    let t = shell(&f, &p);
    let plain = pocket3d(&f, &footprint(), &p).expect("plain");
    let map = |t: &Toolpath| {
        let mut m = Map::new();
        t.moves.iter().filter(|m| m.kind != MoveKind::Rapid).for_each(|q| {
            m.cut(q, 3.0);
        });
        m.h
    };
    let (a, b) = (map(&t), map(&plain));
    let over = a.iter().zip(&b).filter(|(a, b)| *a - *b > 0.02).count();
    assert!(over * 1000 < a.len(), "{over} of {} columns stand higher than the plain ladder leaves them", a.len());
}
