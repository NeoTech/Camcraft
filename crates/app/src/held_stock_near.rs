//! The own edges of an uncut stock near a piece of steel (#8587, #9489): the facets
//! of its surface, clipped to the box where a jaw or a top meets it. Between two
//! neighbour corners of the clipped facets nothing begins and nothing ends, so one
//! read there stands for the whole length between them. No lattice, so no contact is
//! too narrow to be found.
//! Provenance: our own geometry; the clip is the plain Sutherland-Hodgman method
//! (1974) of `held_stock_uncut`.

use std::cell::OnceCell;

use super::uncut_faces::{At, clip, facets};
use super::{Foot, Held, Plan, Range};

/// Two corners nearer than this are one, mm.
const SAME: f64 = 1e-6;

/// At most so many buckets of an index.
const BUCKETS: usize = 1024;

/// The surface of the stock in a box of a frame: along it, across it, and in Z.
pub(crate) struct Near {
    parts: Vec<Vec<At>>,
    within: [Range; 3],
    /// For each number, made when a section of it is first read: which parts stand in
    /// which slice of the box, so that a section reads the parts near it and not all.
    slices: [OnceCell<Vec<Vec<u32>>>; 3],
}

impl Held {
    /// The surface in the box `within` of the frame `plan`; `None` for a stock whose
    /// surface is not known: an operation cut it, or it is one of more bodies.
    pub(crate) fn near(&self, plan: &Plan, within: [Range; 3]) -> Option<Near> {
        let w = self.surface_read()?;
        let mut parts = Vec::new();
        facets(w, plan, |t| {
            let beside = |k: usize| t.iter().all(|p| p[k] < within[k].0) || t.iter().all(|p| p[k] > within[k].1);
            if (0..3).any(beside) {
                return;
            }
            let part = (0..3).fold(t.to_vec(), |poly, k| clip(&clip(&poly, k, within[k].0, 1.0), k, within[k].1, -1.0));
            if !part.is_empty() {
                parts.push(part);
            }
        });
        Some(Near { parts, within, slices: Default::default() })
    }

    /// The box, along and across `plan` and within `foot`, of where the stock is at the
    /// height `z`; `None`: none of it is there. A stock that is read in columns has it to
    /// a cell, and the box is that much wider.
    pub(crate) fn contact_box(&self, plan: &Plan, foot: Foot, z: f64) -> Option<[Range; 2]> {
        let film = self.tol;
        if let Some(near) = self.near(plan, [foot.0, foot.1, (z - film, z + film)]) {
            return spread(near.parts.iter().flatten().map(|p| (p[0], p[1])), (0.0, foot));
        }
        let corners = [(foot.0.0, foot.1.0), (foot.0.1, foot.1.0), (foot.0.1, foot.1.1), (foot.0.0, foot.1.1)]
            .map(|(u, v)| plan.world(u, v));
        let span = |v: [f64; 4]| v.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |o: Range, v| (o.0.min(*v), o.1.max(*v)));
        let lows = self.lows((span(corners.map(|c| c.0)), span(corners.map(|c| c.1))));
        let at = lows.into_iter().filter(|(_, _, low)| (low - z).abs() <= film).map(|(x, y, _)| plan.local(x, y));
        let within = |r: Range, v: f64| v >= r.0 && v <= r.1;
        spread(at.filter(|p| within(foot.0, p.0) && within(foot.1, p.1)), (self.kept.body.dex.cell, foot))
    }

    /// Is the surface of the stock known, as [`Held::near`] reads it?
    pub(crate) fn has_surface(&self) -> bool {
        self.surface_read().is_some()
    }
}

/// The box of `points`, wider by `grow` and no wider than `foot`.
fn spread(points: impl Iterator<Item = (f64, f64)>, (grow, foot): (f64, Foot)) -> Option<[Range; 2]> {
    let none = (f64::INFINITY, f64::NEG_INFINITY);
    let [u, v] = points.fold([none; 2], |[u, v], p| [(u.0.min(p.0), u.1.max(p.0)), (v.0.min(p.1), v.1.max(p.1))]);
    let cut = |a: Range, b: Range| Some(((a.0 - grow).max(b.0), (a.1 + grow).min(b.1))).filter(|r| r.1 >= r.0);
    Some([cut(u, foot.0)?, cut(v, foot.1)?])
}

impl Near {
    /// The slice of number `of` that `v` is in.
    fn slice(&self, of: usize, v: f64, count: usize) -> usize {
        let (lo, hi) = self.within[of];
        let t = (v - lo) / (hi - lo);
        if t > 0.0 { ((t * count as f64) as usize).min(count - 1) } else { 0 }
    }

    /// The parts that the section where number `at` is `v` can cut.
    fn cut_by(&self, at: usize, v: f64) -> impl Iterator<Item = &Vec<At>> {
        let slices = self.slices[at].get_or_init(|| {
            let count = (self.parts.len() / 8).clamp(1, BUCKETS);
            let mut out = vec![Vec::new(); count];
            for (k, part) in self.parts.iter().enumerate() {
                let (lo, hi) = part.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |o: Range, p| (o.0.min(p[at]), o.1.max(p[at])));
                for slice in &mut out[self.slice(at, lo - SAME, count)..=self.slice(at, hi + SAME, count)] {
                    slice.push(k as u32);
                }
            }
            out
        });
        slices.get(self.slice(at, v, slices.len())).into_iter().flatten().filter_map(|&k| self.parts.get(k as usize))
    }

    /// The lengths along number `of` between two neighbour corners, the longest first.
    /// `at`: only of the section where number `at.0` is `at.1`.
    pub(crate) fn lengths(&self, of: usize, at: Option<(usize, f64)>) -> Vec<Range> {
        let mut ends = vec![self.within[of].0, self.within[of].1];
        match at {
            None => ends.extend(self.parts.iter().flatten().map(|p| p[of])),
            Some((k, v)) => {
                for part in self.cut_by(k, v) {
                    ends.extend(clip(&clip(part, k, v - SAME, 1.0), k, v + SAME, -1.0).iter().map(|p| p[of]));
                }
            }
        }
        ends.sort_by(f64::total_cmp);
        let mut out: Vec<Range> = Vec::new();
        let mut from = ends[0];
        for &to in &ends[1..] {
            if to - from > SAME {
                out.push((from, to));
                from = to;
            }
        }
        out.sort_by(|a, b| (b.1 - b.0).total_cmp(&(a.1 - a.0)));
        out
    }

    /// Does the surface itself stand in the section where number `at.0` is `at.1`,
    /// over more than `tall` of height? For a surface with a gap, that has no inside.
    pub(crate) fn stands(&self, at: (usize, f64), tall: f64) -> bool {
        self.cut_by(at.0, at.1).any(|part| {
            let cut = clip(&clip(part, at.0, at.1 - SAME, 1.0), at.0, at.1 + SAME, -1.0);
            let z = cut.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |o: Range, p| (o.0.min(p[2]), o.1.max(p[2])));
            z.1 - z.0 > tall
        })
    }
}
