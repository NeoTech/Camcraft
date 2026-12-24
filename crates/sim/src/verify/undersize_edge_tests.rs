//! #8172: the solid law at an undersize wall loses nothing against the
//! plain grant (main's law). A seeded A/B of `solid_hits_relieved` (the
//! undersize granted radially) and `solid_hits_undersize` (the capped
//! edge at the plain tolerance) over random feeds, plunges and rapids,
//! upright and posed, for a flat, a bull nose and a ball: every move the
//! grant convicts is convicted, a Gouge stays a Gouge. And a rapid through
//! the part at a deep undersize is a rapid in the part.
//! Our own fixtures and law; no outside source.

use super::super::probe::Cutter;
use super::super::solid::{SolidLaw, solid_hits_relieved, solid_hits_undersize};
use super::super::types::Warning;
use crate::cl::{Move, MoveKind, Toolpath};
use crate::geometry::{Point3, Triangle};

/// An axis-aligned box, its faces turned out.
fn block(lo: [f64; 3], hi: [f64; 3], f: &mut Vec<Triangle>) {
    let p = |i: usize| Point3::new(if i & 1 == 0 { lo[0] } else { hi[0] }, if i & 2 == 0 { lo[1] } else { hi[1] }, if i & 4 == 0 { lo[2] } else { hi[2] });
    // Each face: four corners counter-clockwise seen from outside.
    for q in [[0, 2, 3, 1], [4, 5, 7, 6], [0, 1, 5, 4], [2, 6, 7, 3], [0, 4, 6, 2], [1, 3, 7, 5]] {
        f.push(Triangle::new(p(q[0]), p(q[1]), p(q[2])));
        f.push(Triangle::new(p(q[0]), p(q[2]), p(q[3])));
    }
}

/// A boss 20 x 20 to Z 10 standing on a base 60 x 60 to Z 5.
fn bossed() -> Vec<Triangle> {
    let mut f = Vec::new();
    block([-30.0, -30.0, 0.0], [30.0, 30.0, 5.0], &mut f);
    block([-10.0, -10.0, 5.0], [10.0, 10.0, 10.0], &mut f);
    f
}

fn cutter(radius: f64, corner_r: f64) -> Cutter {
    Cutter {
        radius,
        corner_r,
        tip_angle: 0.0,
        flute_len: 20.0,
        shank_radius: radius,
        shank_len: 30.0,
        holder_radius: 2.0 * radius + 10.0,
        holder_len: 30.0,
        body: None,
        neck: None,
        undercut: None,
        pilot: None,
    }
}

struct Lcg(u64);

impl Lcg {
    fn f(&mut self) -> f64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((self.0 >> 11) as f64) / ((1u64 << 53) as f64)
    }
    fn r(&mut self, a: f64, b: f64) -> f64 {
        a + (b - a) * self.f()
    }
}

fn found(w: &Warning) -> Option<(u8, usize)> {
    match w {
        Warning::Gouge { at } => Some((0, *at)),
        Warning::RapidInPart { at } => Some((1, *at)),
        Warning::ShankHit { at, .. } => Some((2, *at)),
        _ => None,
    }
}

#[test]
fn the_capped_edge_convicts_every_move_the_plain_grant_does() {
    let facets = bossed();
    let mut rng = Lcg(8172);
    let (mut main_hits, mut lost) = (0usize, Vec::new());
    for c in [cutter(3.0, 0.0), cutter(5.0, 1.0), cutter(3.0, 3.0)] {
        for frac in [0.0, 0.01, 0.3, 0.8, 0.95, 0.99] {
            for tol in [0.01, 0.003] {
                let u = frac * c.radius;
                let mut moves = Vec::new();
                for _ in 0..40 {
                    let (x, y, z) = (rng.r(-22.0, 22.0), rng.r(-22.0, 22.0), rng.r(3.0, 11.0));
                    let (len, a, k) = (rng.r(0.0, 6.0), rng.r(0.0, std::f64::consts::TAU), rng.f());
                    let (kind, to) = if k < 0.25 {
                        (MoveKind::Plunge, Point3::new(x, y, z - rng.r(0.0, 3.0)))
                    } else if k < 0.5 {
                        (MoveKind::Rapid, Point3::new(x + len * a.cos(), y + len * a.sin(), z + rng.r(-1.0, 1.0)))
                    } else {
                        (MoveKind::Feed, Point3::new(x + len * a.cos(), y + len * a.sin(), z + rng.r(-0.5, 0.5)))
                    };
                    let mut m = Move::new(kind, Point3::new(x, y, z), to, (kind != MoveKind::Rapid).then_some(500.0));
                    if rng.f() < 0.3 {
                        let (th, ph) = (rng.r(0.0, 0.5), rng.r(0.0, std::f64::consts::TAU));
                        m = m.with_axis([th.sin() * ph.cos(), th.sin() * ph.sin(), th.cos()]);
                    }
                    moves.push(m);
                }
                let path = Toolpath { moves, ..Toolpath::default() };
                let law = SolidLaw { step: 0.25, allow: tol + u, hole_walls: false };
                let main: Vec<_> = solid_hits_relieved(&path, &facets, &c, &law, &[]).iter().filter_map(found).collect();
                let head: Vec<_> = solid_hits_undersize(&path, &facets, &c, &law, &[], tol).iter().filter_map(found).collect();
                main_hits += main.len();
                for (k, i) in &main {
                    let kept = if *k == 0 { head.contains(&(0, *i)) } else { head.iter().any(|(_, j)| j == i) };
                    if !kept {
                        lost.push(format!("r {} cr {} u {u} tol {tol}: {:?}", c.radius, c.corner_r, path.moves[*i]));
                    }
                }
            }
        }
    }
    assert!(main_hits > 100, "the probe reaches the part: {main_hits}");
    assert!(lost.is_empty(), "{} lost of {main_hits}: {:?}", lost.len(), &lost[..lost.len().min(5)]);
}

#[test]
fn a_rapid_through_the_part_at_a_deep_undersize_is_in_the_part() {
    // A bull nose r 5 R1 at 3 mm under: the edge is capped at 2 mm and
    // judged at the plain tolerance. A rapid across the boss 2 mm under
    // its top is in the part; the full grant on the capped edge (3.01
    // radially) would leave it no radius at all.
    let facets = bossed();
    let c = cutter(5.0, 1.0);
    let law = SolidLaw { step: 0.25, allow: 0.01 + 3.0, hole_walls: false };
    let rapid = |z: f64| Toolpath {
        moves: vec![Move::new(MoveKind::Rapid, Point3::new(-25.0, 0.0, z), Point3::new(25.0, 0.0, z), None)],
        ..Toolpath::default()
    };
    let w = solid_hits_undersize(&rapid(8.0), &facets, &c, &law, &[], 0.01);
    assert!(w.contains(&Warning::RapidInPart { at: 0 }), "{w:?}");
    assert!(solid_hits_undersize(&rapid(10.5), &facets, &c, &law, &[], 0.01).is_empty(), "over the boss is clean");
}
