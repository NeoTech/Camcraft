//! #10093, review 6571600403: random leaning faces, ridges and collars beside
//! the lead-in of a tapped hole, in the part and in one or two more bodies. The
//! judge reads the sections that the shapes are drawn from, and has no code of
//! the check. A job that `main` refused with a real cut must stay refused.

use super::jobs::{SIZES, Size, roll, size_of};
use super::*;
use crate::stock_sim::tap_bore::OTHER_LEAN;

/// How far out each shape goes, and the top of the drawing.
const FAR: f64 = 9.0;
const HIGH: f64 = 5.0;

/// A closed outline in (r, z), drawn as a prism to each side of X or as a part
/// of a ring.
#[derive(Clone, Debug)]
pub(super) struct Shape {
    pub line: Vec<(f64, f64)>,
    /// Half of the width of a prism, or the share of the circle of a ring.
    pub wide: Result<f64, f64>,
    /// Where it stands about the axis, radians.
    pub turn: f64,
    /// The body that it is part of; 0 is the part with the hole.
    pub body: usize,
}

#[derive(Clone, Debug)]
pub(super) struct Faces {
    pub size: Size,
    pub drill: f64,
    /// The outline of the hole from the foot of its wall up, (r, z).
    pub above: Vec<(f64, f64)>,
    pub foot: f64,
    /// Open below into a relief; else a blind hole with a cone.
    pub open: bool,
    pub tip: f64,
    pub flats: usize,
    /// How much the hole is out of plumb, mm for each mm.
    pub lean: f64,
    pub shapes: Vec<Shape>,
}

impl Shape {
    /// The part of the outline at the height `z`, from the inside out.
    fn at(&self, z: f64) -> Option<(f64, f64)> {
        let ends = self.line.iter().zip(self.line.iter().cycle().skip(1));
        let hits = ends.filter(|(a, b)| (a.1 > z) != (b.1 > z)).map(|(a, b)| a.0 + (z - a.1) / (b.1 - a.1) * (b.0 - a.0));
        let (lo, hi) = hits.fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), r| (lo.min(r), hi.max(r)));
        (lo < hi).then_some((lo, hi))
    }

    /// The nearest metal at the angle `a` and the height `z`.
    fn near(&self, a: f64, z: f64) -> f64 {
        use std::f64::consts::{PI, TAU};
        let a = (a - self.turn + PI).rem_euclid(TAU) - PI;
        let Some((lo, hi)) = self.at(z) else { return f64::INFINITY };
        let r = lo / a.cos();
        match self.wide {
            Err(share) if a.abs() <= share * PI => lo,
            Ok(_) if lo <= 0.0 && hi >= 0.0 => 0.0,
            Ok(half) if a.cos() > 1e-6 && lo > 0.0 && (r * a.sin()).abs() <= half => r,
            _ => f64::INFINITY,
        }
    }

    fn mesh(&self) -> Vec<Triangle> {
        let (sin, cos) = self.turn.sin_cos();
        let steps = self.wide.map_or_else(|share| (share * 128.0).ceil() as i32, |_| 1);
        let p = |(r, z): (f64, f64), k: i32| {
            let s = 2.0 * f64::from(k) / f64::from(steps) - 1.0;
            let (x, y) = match self.wide {
                Ok(half) => (r, half * s),
                Err(share) => (r * (std::f64::consts::PI * share * s).cos(), r * (std::f64::consts::PI * share * s).sin()),
            };
            Point3::new(x * cos - y * sin, x * sin + y * cos, z)
        };
        let mut out = Vec::new();
        for k in 0..steps {
            for (a, b) in self.line.iter().zip(self.line.iter().cycle().skip(1)) {
                let (a, b, c, d) = (p(*a, k), p(*a, k + 1), p(*b, k + 1), p(*b, k));
                out.extend([Triangle::new(a, b, c), Triangle::new(a, c, d)]);
            }
        }
        for k in [0, steps].into_iter().filter(|_| self.wide != Err(1.0)) {
            out.extend((1..self.line.len() - 1).map(|i| Triangle::new(p(self.line[0], k), p(self.line[i], k), p(self.line[i + 1], k))));
        }
        out
    }
}

impl Faces {
    /// The hole that is asked for, at the height `z`: what stands outside it is
    /// metal of the part, or its lead-in.
    fn outline(&self, z: f64) -> f64 {
        let d1 = self.size.d1;
        if z < self.foot {
            return if self.open { d1 + 0.6 } else { d1 };
        }
        let on = self.above.windows(2).find(|w| z >= w[0].1 && z < w[1].1);
        on.map_or(d1, |w| w[0].0 + (z - w[0].1) / (w[1].1 - w[0].1) * (w[1].0 - w[0].0))
    }

    /// The most that the drill cuts of a shape that stands more than `hidden`
    /// inside the hole; `angles` for each turn, and `step` in height. A ring
    /// round the full circle whose least radius is D1, within the fit, is a hole
    /// of the thread with its chamfer: `main` posts it where no lead-in is.
    pub(super) fn cut(&self, hidden: f64, angles: u32, step: f64) -> f64 {
        let mut most = 0.0_f64;
        for k in 0..((HIGH - self.tip) / step) as u32 {
            let z = self.tip + (f64::from(k) + 0.5) * step;
            let hole = self.outline(z);
            let threaded = |s: &&Shape| s.wide == Err(1.0) && (s.line.iter().map(|p| p.0).fold(f64::INFINITY, f64::min) - self.size.d1).abs() <= self.size.fit;
            if self.lean == 0.0 && !self.shapes.iter().any(|s| s.at(z).is_some_and(|(lo, _)| lo < self.drill)) {
                continue;
            }
            let shapes: Vec<&Shape> = self.shapes.iter().filter(|s| !threaded(s)).collect();
            for a in (0..angles).map(|a| std::f64::consts::TAU * f64::from(a) / f64::from(angles)) {
                let mut near = shapes.iter().map(|s| s.near(a, z)).fold(f64::INFINITY, f64::min);
                if self.lean > 0.0 {
                    near = near.min(hole + self.lean * z * a.cos());
                }
                // The point of the drill has not its full radius.
                if near < hole - hidden && z > self.tip + 0.6 * near {
                    most = most.max(self.drill - near);
                }
            }
        }
        most
    }

    pub(super) fn bodies(&self) -> Vec<Vec<Triangle>> {
        let d1 = self.size.d1;
        let mut line = if self.open {
            vec![(FAR, self.foot - 3.0), (d1 + 0.6, self.foot - 3.0), (d1 + 0.6, self.foot)]
        } else {
            vec![(0.0, self.foot - 0.6 * d1)]
        };
        line.extend(&self.above);
        let p = |p: Point3| Point3::new(p.x + self.lean * p.z, p.y, p.z);
        let mut bodies = vec![turned_by(&line, self.flats).into_iter().map(|t| Triangle::new(p(t.a), p(t.b), p(t.c))).collect::<Vec<_>>()];
        for s in &self.shapes {
            bodies.resize(bodies.len().max(s.body + 1), Vec::new());
            bodies[s.body].extend(s.mesh());
        }
        bodies
    }
}

fn turned_by(line: &[(f64, f64)], flats: usize) -> Vec<Triangle> {
    let p = |(r, z): (f64, f64), k: usize| {
        let a = std::f64::consts::TAU * (k % flats) as f64 / flats as f64;
        Point3::new(r * a.cos(), r * a.sin(), z)
    };
    let quad = |k: usize, w: &[(f64, f64)]| {
        let (a, b, c, d) = (p(w[0], k), p(w[0], k + 1), p(w[1], k + 1), p(w[1], k));
        [Triangle::new(a, b, c), Triangle::new(a, c, d)]
    };
    (0..flats).flat_map(|k| line.windows(2).flat_map(move |w| quad(k, w))).collect()
}

/// A hole with a lead-in, and one to three shapes.
pub(super) fn random_faces(seed: u64) -> Faces {
    let mut state = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
    for _ in 0..8 {
        roll(&mut state);
    }
    let mut next = |lo: f64, hi: f64| lo + (hi - lo) * roll(&mut state);
    let size = size_of(SIZES[next(0.0, 6.0) as usize]);
    let Size { d1, pitch, drills, .. } = size;
    let drill = drills[next(0.0, 2.0) as usize];
    let foot = -next(4.0, 8.0);
    let open = next(0.0, 1.0) < 0.6;
    let tip = if open { foot - next(0.5, 2.5) } else { foot - 0.6 * d1 };
    // The slim lead-in that `main` refuses, in most jobs; then a wide recess.
    let high = next(0.5, 1.0) * pitch;
    let mut above = vec![(d1, foot), (d1, 0.0)];
    if next(0.0, 1.0) < 0.85 {
        above.push((d1 + high * next(1.2, 2.8).to_radians().tan(), high));
    }
    let end = above[above.len() - 1].1;
    above.extend([(FAR - 1.0, end), (FAR - 1.0, HIGH)]);
    let flats = [128, 128, 128, 96, 48, 24, 12][next(0.0, 7.0) as usize];
    let lean = if next(0.0, 1.0) < 0.08 { next(0.0005, 0.02) } else { 0.0 };
    let count = next(1.0, 3.5) as usize;
    let shapes = (0..count).map(|_| {
        // How far out for each mm of height: the normal leans 0.5 to 0.72 often.
        let mut slope = || {
            let n = if next(0.0, 1.0) < 0.5 { next(0.5, 0.72) } else { next(0.0, 0.98) };
            n / (1.0 - n * n).sqrt()
        };
        let (s, back) = (slope(), slope());
        let near = if next(0.0, 1.0) < 0.2 { d1 } else { d1 + next(-0.2, 0.3) };
        // At the mouth, at the foot, over, in and under the hole.
        let z = [0.0, foot, end, next(foot, 0.0), next(tip, foot), next(0.0, 3.0)][next(0.0, 6.0) as usize];
        let rise = [0.05, 0.3, next(0.1, 2.0)][next(0.0, 3.0) as usize];
        let out = FAR.max(near + s * rise);
        let line = match next(0.0, 7.0) as usize {
            // The toe is down; the nose is up.
            0 | 1 => vec![(near, z), (FAR, z), (out, z + rise), (near + s * rise, z + rise)],
            2 => vec![(near, z), (near + s * rise, z - rise), (out, z - rise), (FAR, z)],
            // A ridge that leans to each side.
            3 | 4 => vec![(near, z), (near + back * rise, z - rise), (near + s * rise, z + rise)],
            // A wall at D1 over a face that leans in, and one that turns back.
            5 => {
                let inside = if next(0.0, 1.0) < 0.3 { d1 * next(0.05, 0.9) } else { d1 - next(0.0, 0.2) };
                let (s, back) = (s.max(0.1), back.max(0.1));
                let low = z - (d1 - inside) / s;
                vec![(d1, z + rise), (d1, z), (inside, low), (d1 + 1.5, low - (d1 + 1.5 - inside) / back), (d1 + 1.5, z + rise)]
            }
            // A slab across the hole, or a wedge whose edge is past the axis.
            _ => {
                let a = if next(0.0, 1.0) < 0.5 { near } else { -FAR };
                let up = s.min(1.2) * (FAR - a);
                vec![(a, z), (FAR, z + up), (FAR, z + up + 0.5), (a, z + 0.5)]
            }
        };
        // A shape over the axis is no ring.
        let wide = if line[0].0 < 0.0 {
            Ok(6.0)
        } else if next(0.0, 1.0) < 0.6 {
            Ok([next(0.4, 1.0), next(1.0, 8.0)][next(0.0, 2.0) as usize])
        } else {
            Err([1.0, next(0.05, 0.99)][next(0.0, 2.0) as usize])
        };
        Shape { line, wide, turn: next(-3.1, 3.1), body: next(0.0, 3.0) as usize }
    });
    let shapes = shapes.collect();
    Faces { size, drill, above, foot, open, tip, flats, lean, shapes }
}

/// The rule of `main` before #10093, on one list of facets.
pub(super) fn before(facets: &[Triangle], walls: &[ThreadWall], ring: [f64; 2], tip: f64) -> bool {
    let own = |r: &f64| walls.iter().any(|w| w.has(*r));
    let steep = || facets.iter().filter(|t| top(t) > tip).filter_map(|t| steep_radii(t, 0.0, 0.0, OTHER_LEAN).map(|r| (t, r)));
    let mouth = steep().filter(|(_, r)| r.iter().all(own)).map(|(t, _)| top(t)).reduce(f64::max);
    steep().any(|(t, r)| {
        let near = nearest(t, 0.0, 0.0);
        let over = mouth.is_some_and(|m| top(t) > m + 1e-6);
        r.iter().all(|r| *r > ring[0] && *r < ring[1] && !own(r)) || (over && r.iter().any(|r| *r >= ring[1]) && near > ring[0] && near < ring[1])
    })
}

/// The answers of `main` and of this rule on `job`, for the drill alone.
pub(super) fn answers(job: &Faces) -> [bool; 2] {
    let Size { d1, fit, pitch, half_band, .. } = job.size;
    let wall = ThreadWall { r: d1, fit, pitch, thread: [job.foot - 9.0, f64::INFINITY], major: d1 + 0.5413 * pitch };
    let ring = [job.drill - half_band - TOL, job.drill - TOL];
    let bodies = job.bodies();
    let each: Vec<&[Triangle]> = bodies.iter().map(Vec::as_slice).collect();
    let main = before(&bodies.concat(), &[wall], ring, job.tip) || bodies.iter().any(|b| before(b, &[wall], ring, job.tip));
    [main, other_wall(&each, [0.0, 0.0], &[wall], ring, job.tip)]
}

#[test]
fn a_cut_that_main_refused_stays_refused() {
    let (mut both, mut freed) = (0, 0);
    for seed in 1..=4000 {
        let job = random_faces(seed);
        let [main, now] = answers(&job);
        both += usize::from(main && now);
        if main && !now {
            // The reduced drill is not asked here: this rule alone holds them.
            let cut = job.cut(0.02, 720, 0.01);
            assert!(cut <= 0.0135, "seed {seed} posts a cut of {cut}: {job:?}");
            freed += 1;
        }
    }
    assert!(both > 1000 && freed > 15, "{both} held by both, {freed} freed");
}
