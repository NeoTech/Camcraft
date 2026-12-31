//! #10093: random mouths of tapped holes in six thread sizes: lead-ins, fillets,
//! and shoulders of each kind beside them. A judge that reads the drawn shape by
//! angle and height, and has no code of the check, says if the drill cuts metal
//! that is no lead-in of the hole.

use super::*;

/// Major diameter and pitch: M6, M8, M10, M12, 1/4-20 and 3/8-16.
pub(super) const SIZES: [(f64, f64); 6] = [(6.0, 1.0), (8.0, 1.25), (10.0, 1.5), (12.0, 1.75), (6.35, 1.27), (9.525, 1.5875)];

/// A thread by the code's own table (ISO 724, ISO 965-1, ISO 2306).
#[derive(Clone, Copy, Debug)]
pub(super) struct Size {
    /// Half of D1, and how far a wall may stand off it.
    pub d1: f64,
    pub fit: f64,
    pub pitch: f64,
    /// Half of TD1 (6H): what the credit starts at under the drill.
    pub half_band: f64,
    /// The radii of its tap drill and of a drill at the top of the band.
    pub drills: [f64; 2],
}

pub(super) fn size_of((major, pitch): (f64, f64)) -> Size {
    use camcraft_tools::thread_table::{ThreadHand, ThreadSpec, basic_minor, tap_drill, td1_6h};
    let spec = ThreadSpec::custom(major, pitch, ThreadHand::Right);
    let (d1, pilot, band) = (basic_minor(&spec), tap_drill(&spec).expect("a drill"), td1_6h(pitch).expect("a band"));
    Size { d1: 0.5 * d1, fit: (0.25 * (pilot - d1)).clamp(0.0025, 0.02), pitch, half_band: 0.5 * band, drills: [0.5 * pilot, 0.5 * (d1 + band)] }
}

/// The height of the drawing over the mouth.
const HIGH: f64 = 6.0;

/// Metal on one side, over the angles where it stands.
#[derive(Clone, Copy, Debug)]
pub(super) enum Side {
    /// A flat front: nearest distance, half width, from, to, draft.
    Front(f64, f64, f64, f64, f64),
    /// A piece of a cone: radius, share of the circle, from, to, draft.
    Arc(f64, f64, f64, f64, f64),
}

#[derive(Clone, Debug)]
pub(super) struct Job {
    pub size: Size,
    pub drill: f64,
    /// The round outline over the mouth: (r, height), up to `HIGH`.
    pub above: Vec<(f64, f64)>,
    pub side: Option<Side>,
    /// How far the outline over the mouth stands off the axis.
    pub off: f64,
    pub second_body: bool,
    pub plate: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Answer {
    Right,
    Wrong,
    /// Some hundredths decide, or the shape has two readings.
    Unclear,
}

impl Side {
    /// The distance of the metal at the angle `a` and the height `h`.
    fn at(self, a: f64, h: f64) -> f64 {
        let a = (a + std::f64::consts::PI).rem_euclid(std::f64::consts::TAU) - std::f64::consts::PI;
        match self {
            Self::Front(near, half, lo, hi, draft) => {
                let x = near + (h - lo) * draft;
                let y = x * a.tan();
                if a.abs() < 1.5 && h >= lo && h <= hi && y.abs() <= half { x.hypot(y) } else { f64::INFINITY }
            }
            Self::Arc(r, share, lo, hi, draft) => {
                if a.abs() <= share * std::f64::consts::PI && h >= lo && h <= hi { r + (h - lo) * draft } else { f64::INFINITY }
            }
        }
    }
}

impl Job {
    /// The round outline at the height `h`, and how much it opens there.
    fn outline(&self, h: f64) -> (f64, f64) {
        let mut low = (self.size.d1, 0.0);
        for &(r, z) in &self.above {
            if h <= z && z > low.1 {
                let opens = (r - low.0) / (z - low.1);
                return (low.0 + (h - low.1) * opens, opens);
            }
            low = (r, z);
        }
        (low.0, 0.0)
    }

    /// The answer of the judge. A cut counts from `least` on.
    pub(super) fn judged(&self) -> Answer {
        let cuts = [0.0065, 0.0135].map(|least| self.wrong(least));
        if cuts[0] != cuts[1] || self.two_readings() {
            return Answer::Unclear;
        }
        if cuts[0] { Answer::Wrong } else { Answer::Right }
    }

    fn wrong(&self, least: f64) -> bool {
        let pitch = self.size.pitch;
        (0..(HIGH / 0.02) as usize).any(|k| {
            let h = (k as f64 + 0.5) * 0.02;
            let (r, _) = self.outline(h);
            let round = r + self.off.abs() < self.drill - least && h > pitch + 0.02;
            let aside = self.off.abs() > 0.004 && r - self.off.abs() < self.drill - least;
            let side = self.side.is_some_and(|s| (0..240).any(|a| s.at(f64::from(a) * std::f64::consts::PI / 120.0, h) < (self.drill - least).min(r - 0.004)));
            round || aside || side
        })
    }

    /// A round outline that opens less than the part under it, inside one
    /// pitch, and metal at the size of the wall itself.
    fn two_readings(&self) -> bool {
        let Size { d1, pitch, .. } = self.size;
        let mut before = 0.0;
        let bends = (0..(pitch / 0.01) as usize).any(|k| {
            let (r, opens) = self.outline((k as f64 + 0.5) * 0.01);
            let bend = opens < before - 1e-6 && r < self.drill;
            before = opens;
            bend
        });
        let at_d1 = match self.side {
            Some(Side::Front(near, half, .., lo, hi, draft)) => near.hypot(half) < d1 + 0.03 && (hi - lo) * draft < 0.03 && near > d1 - 0.03,
            Some(Side::Arc(r, _, lo, hi, draft)) => (r - d1).abs() < 0.03 && r + (hi - lo) * draft < d1 + 0.03,
            None => false,
        };
        bends || at_d1
    }

    /// A cut that this check does not read, as before #10093 (the decision file
    /// names each): metal that it cannot tell from the wall at D1, and an
    /// outline that leans more than a steep wall or stands off the axis.
    pub(super) fn limit(&self) -> bool {
        let Size { d1, fit, pitch, .. } = self.size;
        let own = |r: f64| (r - d1).abs() <= fit;
        // The first part of a steep lead-in is in the fit: the mouth is there.
        let mouth = self.above.iter().filter(|p| p.0 - self.off <= d1 + fit).map(|p| p.1).fold(0.0, f64::max);
        let side = self.side.is_none_or(|side| match side {
            Side::Front(near, half, lo, hi, draft) => near > self.drill - 0.0135 || hi <= mouth || (own(near.hypot(half)) && own((near + (hi - lo) * draft).hypot(half))),
            Side::Arc(r, _, lo, hi, draft) => r > self.drill - 0.0135 || hi <= mouth || (own(r) && own(r + (hi - lo) * draft)),
        });
        // A steep bore of another size over the lead-in is no limit.
        let bore = (0..(HIGH / 0.02) as usize).map(|k| (k as f64 + 0.5) * 0.02).filter(|h| *h > pitch + 0.02).any(|h| {
            let (r, opens) = self.outline(h);
            r < self.drill - 0.0135 && opens < 0.045
        });
        side && (!bore || self.off > 0.0)
    }

    /// The bodies of the drawing, the mouth at the height 0.
    pub(super) fn bodies(&self) -> Vec<Vec<Triangle>> {
        let d1 = self.size.d1;
        let mut part = around(&[(d1, -12.0), (d1, 0.0)], 1.0, 0.0);
        let mut low = (d1, 0.0);
        for &to in &self.above {
            // The corner of a step stays on the wall; only the top moves.
            part.extend(around(&[low, to], 1.0, self.off));
            low = to;
        }
        let side = match self.side {
            Some(Side::Front(near, half, lo, hi, draft)) => {
                let p = |y: f64, z: f64| Point3::new(near + (z - lo) * draft, y, z);
                let back = |y: f64, z: f64| Point3::new(near + 9.0, y * 1.2, z);
                let (a, b, c, d) = (p(-half, lo), p(half, lo), p(half, hi), p(-half, hi));
                let mut f = vec![Triangle::new(a, b, c), Triangle::new(a, c, d)];
                for y in [-half, half] {
                    f.push(Triangle::new(p(y, lo), back(y, lo), back(y, hi)));
                    f.push(Triangle::new(p(y, lo), back(y, hi), p(y, hi)));
                }
                f
            }
            Some(Side::Arc(r, share, lo, hi, draft)) => around(&[(r, lo), (r + (hi - lo) * draft, hi)], share, 0.0),
            None => Vec::new(),
        };
        let mut bodies = vec![part];
        if self.second_body {
            bodies.push(side);
        } else {
            bodies[0].extend(side);
        }
        if self.plate {
            bodies.push(around(&[(d1, HIGH + 1.0), (d1, HIGH + 4.0)], 1.0, 0.0));
        }
        bodies
    }
}

/// The walls of `line`, (r, z) pairs from the foot up, over `share` of the
/// circle; `off` moves the ends over the mouth along X.
fn around(line: &[(f64, f64)], share: f64, off: f64) -> Vec<Triangle> {
    let flats = 128;
    let part = ((share * f64::from(flats)) as i32).max(1);
    let p = |(r, z): (f64, f64), k: i32| {
        let a = std::f64::consts::TAU * f64::from(k) / f64::from(flats);
        Point3::new(r * a.cos() + if z > 0.0 { off } else { 0.0 }, r * a.sin(), z)
    };
    (0..part)
        .map(|k| k - part / 2)
        .flat_map(|k| {
            line.windows(2).flat_map(move |w| {
                let (a, b, c, d) = (p(w[0], k), p(w[0], k + 1), p(w[1], k + 1), p(w[1], k));
                [Triangle::new(a, b, c), Triangle::new(a, c, d)]
            })
        })
        .collect()
}

/// The next number from 0 to 1 (a xorshift of our own; the same each run).
pub(super) fn roll(state: &mut u64) -> f64 {
    *state ^= *state << 13;
    *state ^= *state >> 7;
    *state ^= *state << 17;
    (*state >> 11) as f64 / (1u64 << 53) as f64
}

pub(super) fn random_job(seed: u64) -> Job {
    let mut state = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
    for _ in 0..8 {
        roll(&mut state);
    }
    let mut next = |lo: f64, hi: f64| lo + (hi - lo) * roll(&mut state);
    let size = size_of(SIZES[next(0.0, 6.0) as usize]);
    let Size { d1, pitch, drills, .. } = size;
    let drill = drills[next(0.0, 2.0) as usize];
    let tan = |degrees: f64| degrees.to_radians().tan();
    // The outline over the mouth.
    let mut above: Vec<(f64, f64)> = Vec::new();
    match next(0.0, 7.0) as usize {
        // One cone or two, up to one pitch high.
        0 | 1 => above.push((0.0, next(0.2, 1.0) * pitch)),
        2 => above.extend([(0.0, next(0.2, 0.5) * pitch), (0.0, next(0.5, 1.0) * pitch)]),
        // A fillet.
        3 | 4 => {
            let (radius, chords) = (next(0.5, 9.0), next(6.0, 24.0) as u32);
            let turn = |k: u32| std::f64::consts::FRAC_PI_2 * f64::from(k) / f64::from(chords);
            above.extend((1..chords).map(|k| (d1 + radius * (1.0 - turn(k).cos()), radius * turn(k).sin())).take_while(|p| p.1 < HIGH));
        }
        // A bore of another size, with a draft, over a short cone.
        5 => {
            let (high, r) = (next(0.2, 1.0) * pitch, d1 + next(0.02, 0.2));
            above.extend([(r, high), (r + (HIGH - high) * tan(next(0.0, 0.3)), HIGH)]);
        }
        // Nothing: the mouth is in a recess.
        _ => {}
    }
    let (mut z, mut r, mut degrees) = (0.0, d1, 0.0);
    for p in &mut above {
        if p.0 == 0.0 {
            degrees = if next(0.0, 1.0) < 0.7 { next(0.3, 2.8) } else { next(3.0, 45.0) }.max(degrees * next(0.7, 1.4));
            r += (p.1 - z) * tan(degrees);
            *p = (r, p.1);
        }
        z = p.1;
    }
    // Out of the drill for the remainder.
    let last = above.last().copied().unwrap_or((d1, 0.0));
    if last.1 < HIGH {
        above.extend([(last.0.max(drill) + 1.5, last.1), (last.0.max(drill) + 1.5, HIGH)]);
    }
    let low: f64 = [0.0, 0.0, -1.0, 0.3][next(0.0, 4.0) as usize];
    let high = low.max(0.0) + next(0.1, 2.5);
    let draft = if next(0.0, 1.0) < 0.5 { 0.0 } else { tan(next(0.2, 2.8)) };
    let near = if low == 0.0 && next(0.0, 1.0) < 0.6 { d1 } else { d1 + next(-0.15, 0.2) };
    let side = match next(0.0, 5.0) as usize {
        0 | 1 => Some(Side::Front(near, if next(0.0, 1.0) < 0.3 { next(0.4, 1.0) } else { next(1.0, 6.0) }, low, high, draft)),
        2 => Some(Side::Arc(near, next(0.05, 0.98), low, high, draft)),
        _ => None,
    };
    let off = if next(0.0, 1.0) < 0.1 { next(0.005, 0.05) } else { 0.0 };
    Job { size, drill, above, side, off, second_body: next(0.0, 1.0) < 0.2, plate: next(0.0, 1.0) < 0.15 }
}

/// The check on `job`: the two radii of the drill's ring, and the answer.
pub(super) fn check(job: &Job, bodies: &[Vec<Triangle>], rule: impl Fn(&[&[Triangle]], &ThreadWall, [f64; 2]) -> bool) -> bool {
    let Size { d1, fit, pitch, half_band, .. } = job.size;
    let wall = ThreadWall { r: d1, fit, pitch, thread: [-12.0, f64::INFINITY], major: d1 + 0.5413 * pitch };
    let bodies: Vec<&[Triangle]> = bodies.iter().map(Vec::as_slice).collect();
    let ring = [job.drill - half_band - TOL, job.drill - TOL];
    // Metal inside the reduced drill has its own verdict.
    let reduced = |h: f64| {
        let side = job.side.map_or(f64::INFINITY, |s| (0..240).map(|a| s.at(f64::from(a) * std::f64::consts::PI / 120.0, h)).fold(f64::INFINITY, f64::min));
        side < ring[0]
    };
    rule(&bodies, &wall, ring) || (0..(HIGH / 0.05) as usize).any(|k| reduced((k as f64 + 0.5) * 0.05))
}

pub(super) fn now(bodies: &[&[Triangle]], wall: &ThreadWall, ring: [f64; 2]) -> bool {
    other_wall(bodies, [0.0, 0.0], &[*wall], ring, -12.0)
}

#[test]
fn random_mouths_get_the_answer_of_a_judge() {
    let (mut held, mut posts, mut right_held, mut limits) = (0, 0, 0, 0);
    for seed in 1..=1500 {
        let job = random_job(seed);
        let refused = check(&job, &job.bodies(), now);
        match job.judged() {
            Answer::Wrong if refused => held += 1,
            Answer::Wrong => {
                assert!(job.limit(), "seed {seed} posts a cut: {job:?}");
                limits += 1;
            }
            Answer::Right if refused => right_held += 1,
            Answer::Right => posts += 1,
            Answer::Unclear => {}
        }
    }
    let counts = format!("{held} wrong and held, {limits} wrong at a limit, {posts} right and posted, {right_held} right and held");
    assert!(held > 450 && limits < 90 && posts > 600 && right_held < 45, "{counts}");
}
