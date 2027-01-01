//! Cylinder reach and path sampling for [`super::FirstTurnLaw`] and
//! [`super::FirstTurnProof`] (#9914, #10108, #10282).
//!
//! Provenance: interval halving with a motion bound and cylinder bounds over
//! the fields of [`super::super::rotary_field`]. Our own design.

use crate::geometry::{Point3, Triangle};

use super::hull::{halves, span, Hull};
use super::super::probe::{Atom, Cutter, Prof};
use super::super::rotary::{RotaryAxis, MAX_SAMPLES};
use super::super::rotary_geom::{add_s, dot, p3, shapes, sub, unit, V3};
use super::{FirstTurn, Stock, TurnWay, MOST_PLACES, PLACE, SWING_STEP, TURN_STEP};

/// Why the reading of a way stopped before its end.
pub(super) enum Stop {
    /// The reader has what it needs.
    Found,
    /// More places than [`MOST_PLACES`].
    TooMany,
}

/// The tool, and the cylinder on the line of the work that holds all the
/// work. It tells with no field how far the tool is from the work.
pub(super) struct Reach {
    pub(super) origin: V3,
    pub(super) dir: V3,
    pub(super) round: f64,
    /// Where the work starts and ends along the line.
    pub(super) ends: (f64, f64),
    pub(super) atoms: Vec<Atom>,
    /// Atoms `[..tool_atoms]` are the tool; any tail is the spindle housing.
    pub(super) tool_atoms: usize,
    pub(super) pilot: f64,
    /// The planes about the work: a place in front of one is not looked up.
    pub(super) hull: Option<Hull>,
    /// The way from the tip to the farthest point of the tool.
    pub(super) far: f64,
    pub(super) step: f64,
}

impl Reach {
    /// `None`: the work or the tool cannot be read.
    pub(super) fn new(ax: &RotaryAxis, (stock, bar): Stock<'_>, part: &[Triangle], cutter: &Cutter, step: f64) -> Option<Self> {
        let (atoms, dir, origin) = (cutter.atoms(), unit(ax.dir)?, p3(ax.origin));
        let off = |p: Point3| {
            let v = across(sub(p3(p), origin), dir);
            dot(v, v).sqrt()
        };
        let corners = || stock.unwrap_or(&[]).iter().chain(part).flat_map(|t| [t.a, t.b, t.c]);
        let round = corners().map(off).chain(bar.map(|b| b.farthest(off))).try_fold(0.0f64, |most, r| r.is_finite().then_some(most.max(r)))?;
        let spans = corners().map(|p| dot(sub(p3(p), origin), dir)).map(|v| (v, v)).chain(bar.map(|b| b.along(origin, dir)));
        let ends = spans.fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), (a, b)| (lo.min(a), hi.max(b)));
        let far = atoms.iter().map(|a| a.z1.hypot(a.rho_peak(a.z0, a.z1))).fold(0.0, f64::max);
        let tool_atoms = atoms.len();
        let known = !atoms.is_empty() && ends.0 <= ends.1 && far.is_finite() && step.is_finite() && step > 0.0;
        known.then(|| Self { origin, dir, round, ends, atoms, tool_atoms, pilot: cutter.pilot_band(), hull: None, far, step })
    }

    pub(super) fn with_housing(mut self, housing: Option<(f64, f64, f64)>) -> Option<Self> {
        if let Some((z0, r, len)) = housing {
            let (z1, far) = (z0 + len, (z0 + len).hypot(r));
            if !(far.is_finite() && z0 >= 0.0 && r >= 0.0 && len >= 0.0) {
                return None;
            }
            self.atoms.push(Atom { z0, z1, prof: Prof::Flat(r), cap: false, seat: false });
            self.far = self.far.max(far);
        }
        Some(self)
    }

    pub(super) fn with_hull(self, stock: Stock<'_>, part: &[Triangle]) -> Self {
        let axis = [self.ends.0, self.ends.1].map(|v| add_s(self.origin, self.dir, v));
        Self { hull: Hull::of(axis, self.dir, stock, part), ..self }
    }

    /// The most that a point of the tool moves over the travel of each axis, mm.
    pub(super) fn travel(&self, turn: &FirstTurn) -> [f64; 3] {
        let swing = turn.joints.map(|deg| self.far * deg.to_radians().abs());
        [(turn.to.z - turn.from_z).abs(), swing[0], swing[1]]
    }

    /// The way from the tool to the cylinder of the work, mm. It is never more
    /// than the true one.
    fn gap(&self, tip: Point3, axis: V3) -> f64 {
        let pieces = shapes(&self.atoms, tip, axis, 0.0, self.pilot);
        let least = pieces.iter().map(|(s, ..)| {
            let (a, b, r) = s.ends();
            let (wa, wb) = (sub(a, self.origin), sub(b, self.origin));
            // The nearest point of the piece's middle line to the axis.
            let (pa, pb) = (across(wa, self.dir), across(wb, self.dir));
            let d = sub(pb, pa);
            let t = if dot(d, d) > 1e-18 { (-dot(pa, d) / dot(d, d)).clamp(0.0, 1.0) } else { 0.0 };
            let near = add_s(pa, d, t);
            // Beside the work, or past one of its ends.
            let (va, vb) = (dot(wa, self.dir), dot(wb, self.dir));
            (dot(near, near).sqrt() - self.round).max(self.ends.0 - va.max(vb)).max(va.min(vb) - self.ends.1) - r
        });
        least.fold(f64::INFINITY, f64::min)
    }

    /// Gives `found` each place of `way` with the tool in the cylinder of the
    /// work and not in front of a plane, until it says that it has what it needs.
    pub(super) fn read(&self, turn: &FirstTurn, way: &TurnWay, found: &mut dyn FnMut(Point3, V3) -> bool) -> Result<(), Stop> {
        match way {
            TurnWay::Stops(stops) => self.along(turn, stops, found),
            TurnWay::Within(times) => self.within(turn, times, found),
        }
    }

    fn along(&self, turn: &FirstTurn, stops: &[[f64; 3]], found: &mut dyn FnMut(Point3, V3) -> bool) -> Result<(), Stop> {
        let mut from = [0.0; 3];
        for &to in stops {
            let down = ((to[0] - from[0]) * (turn.to.z - turn.from_z)).abs();
            let deg = ((to[1] - from[1]) * turn.joints[0]).abs() + ((to[2] - from[2]) * turn.joints[1]).abs();
            let n = (down / self.step).max(deg / TURN_STEP).max(self.far * deg.to_radians() / SWING_STEP).ceil();
            let n = (n as usize).clamp(1, MAX_SAMPLES);
            for k in 0..=n {
                let s = k as f64 / n as f64;
                let (tip, axis) = turn.place([0, 1, 2].map(|i| from[i] + (to[i] - from[i]) * s));
                if self.gap(tip, axis) <= 0.0 && !self.apart(tip, axis) && found(tip, axis) {
                    return Err(Stop::Found);
                }
            }
            from = to;
        }
        Ok(())
    }

    /// [`TurnWay::Within`], the large parts first: each is halved until the tool
    /// cannot get to the work in it, or until one place stands for it.
    fn within(&self, turn: &FirstTurn, times: &[Option<f64>; 3], found: &mut dyn FnMut(Point3, V3) -> bool) -> Result<(), Stop> {
        let travel = self.travel(turn);
        let mut parts = std::collections::VecDeque::from([([0.0; 4], [1.0; 4])]);
        let mut places = 0usize;
        while let Some((lo, hi)) = parts.pop_front() {
            places += 1;
            if places > MOST_PLACES {
                return Err(Stop::TooMany);
            }
            let (at, by) = span(times, &lo, &hi);
            let (tip, axis) = turn.place(at);
            let moved = [0, 1, 2].map(|k| by[k] * travel[k]);
            let most: f64 = moved.iter().sum();
            let gap = self.gap(tip, axis);
            if gap > most {
                continue;
            }
            if gap <= 0.0 && !self.apart(tip, axis) && found(tip, axis) {
                return Err(Stop::Found);
            }
            if most <= PLACE {
                continue;
            }
            parts.extend(halves(times, lo, hi, moved));
        }
        Ok(())
    }
}

/// The part of `v` that is square to the unit `dir`.
fn across(v: V3, dir: V3) -> V3 {
    add_s(v, dir, -dot(v, dir))
}
