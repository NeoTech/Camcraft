//! The lead half of the rotary emitter (#6762): the tangential lead-in
//! and lead-out planned against the emitter's own poses, and posted.
//! The planner reads the moves the emitter will write around the lead -
//! the index or opening rapid that lands over the pass start, the
//! retract or exit that leaves the pass end - so the lead's proof reads
//! the exact chain the whole-program proof will read.
//!
//! A tangent arc or a tangent line (#8079) does not start over the pass
//! start: its plunge first moves across ON the plunge cylinder, chorded
//! as the index chords it, to the point of that cylinder over the lead's
//! start along the join's radial, and comes down along that radial; its
//! lead-out rises along the join's radial onto the retract's cylinder and
//! moves back across on it. So every point of a lead stands at or under
//! the cylinder the tool came down from, as the index's own moves do
//! (`across`). No point of these shapes may stand past the part's axial
//! ends, and no move of them nearer the axis than the join
//! (`rotary_lead::reach`). The half circle's moves are the ones it
//! posted before.
//!
//! Provenance: our own code (#6762); the lead law is `rotary_lead`'s.

use crate::cl::MoveKind;
use crate::geometry::{Point3, Triangle};
use crate::machining2d::{ARC_FIT_TOL, GenError};

use super::super::retip::tip_of;
use super::super::rotary_flow_frame::{cyl_of, station, tool_axis, turn_radius};
use super::super::rotary_flow_unwrap::TAU;
use super::super::rotary_lead::reach::{Reach, floor};
use super::super::rotary_lead::shape::points;
use super::super::rotary_lead::{Body, RotaryLead, add, fits, prove, scale};
use super::{Emitter, INDEX_CHORDS, PI};

#[cfg(test)]
#[path = "lead_column_tests.rs"]
mod column_tests;
#[cfg(test)]
#[path = "lead_across_tests.rs"]
mod across_tests;

/// Where the tool goes once a lead-out is written: the retract onto a
/// hop cylinder, or the program's exit off a band.
#[derive(Clone, Copy, Debug)]
pub(in crate::multiaxis) enum Rise {
    Hop(f64),
    Exit,
}

/// One planned lead: the ball centres it posts (a lead-in's first one
/// is its plunge), all under one held pose; a lead-in that does not
/// start over the pass start first rapids `across` the plunge cylinder
/// (#8079).
pub(in crate::multiaxis) struct LeadPlan {
    across: Vec<Point3>,
    pts: Vec<Point3>,
    pose: [f64; 3],
    into: bool,
}

/// What a lead plan reads besides the pass: the lead's shape, the
/// hop cylinder it must fit under, the model and the chord budget; with
/// a `column` body, the whole tool over each step of the lead too
/// (`rotary_lead_column`, #7985).
#[derive(Clone, Copy)]
pub(in crate::multiaxis) struct LeadRead<'m> {
    pub lead: RotaryLead,
    pub hop: f64,
    pub model: (&'m [Triangle], &'m [[f64; 6]]),
    pub tol: f64,
    pub column: Option<Body>,
    /// The axial span a tangent arc or line stays within (#8079); the
    /// driver states it before the first such lead is planned.
    pub reach: Option<Reach>,
    /// #8079 round 4 (S2): the lowest and the highest station the body
    /// of the same program with the lead off reaches along the axis, when
    /// leaning (`Leads::against`); `None` reads lead-off's body at the join.
    pub off: Option<(f64, f64)>,
}

impl Emitter<'_> {
    /// The clearance cylinder the program opens from.
    pub(in crate::multiaxis) fn clearance(&self) -> f64 {
        self.clear
    }

    /// The lead-in onto the pass `centres`, entered from the `cyl`
    /// cylinder over its start (the index or the opening lands there),
    /// or the reason no lead is proven.
    pub(in crate::multiaxis) fn plan_in(&self, l: LeadRead<'_>, centres: &[Point3], cyl: f64) -> Result<LeadPlan, String> {
        let (Some(&c0), Some(&c1)) = (centres.first(), centres.get(1)) else {
            return Err("the pass holds fewer than two stations".into());
        };
        let axis = tool_axis(self.ax, self.basis, c0).ok_or("the pass start stands on the axis line")?;
        let pose = self.cut_pose(c0, c1 - c0).map_err(|e| e.to_string())?;
        let pts = points(l.lead, c0, c1 - c0, axis, l.tol, true)?;
        fits(self.ax, self.basis, &pts, l.lead, l.hop)?;
        let (v, th, _) = cyl_of(self.ax, self.basis, c0);
        let top = station(self.ax, self.basis, th, v, cyl);
        let air = tool_axis(self.ax, self.basis, top).or(self.held).unwrap_or(pose);
        let next = self.cut_pose(c1, c1 - c0).map_err(|e| e.to_string())?;
        // #8079: across the plunge's cylinder, over the lead's start.
        let across = self.across_to(l.lead, c0, top, pts.first().copied(), cyl)?;
        let path: Vec<Point3> = across.iter().chain(&pts).copied().collect();
        self.within(l, c0, &path, &path)?;
        self.body_within(l, c0, &path, &[pose])?; // #8079 round 4
        let mut chain = Vec::with_capacity(pts.len() + across.len() + 3);
        chain.push((top, air));
        // #7342: leaning, the tool turns at `top`, in the air (`lead`).
        chain.extend((self.tilted() && air != pose).then_some((top, pose)));
        chain.extend(across.iter().map(|&q| (q, pose)));
        chain.extend(pts.iter().map(|&q| (q, pose)));
        chain.push((c1, next));
        prove(l.model, self.r, &chain)?;
        if let Some(body) = &l.column {
            // #7985: the plunge, the turn in the air and the circle, as the
            // tool sweeps them; the pass's own first chord is not the lead's.
            let lead = &chain[..chain.len() - 1];
            body.read((self.ax, self.basis), l.model, (self.r, l.tol), lead, l.hop)?;
        }
        if self.keep.is_some() {
            let mut held = Vec::with_capacity(pts.len() + across.len() + 1);
            held.push(top);
            held.extend_from_slice(&across);
            held.extend_from_slice(&pts);
            self.kept_posed(&held, pose).map_err(|e| e.to_string())?;
        }
        Ok(LeadPlan { across, pts, pose, into: true })
    }

    /// The lead-out off a pass that ended `prev -> last`, before the
    /// `rise` off it, or the reason no lead is proven.
    pub(in crate::multiaxis) fn plan_out(&self, l: LeadRead<'_>, prev: Point3, last: Point3, rise: Rise) -> Result<LeadPlan, String> {
        let pose = self.held.ok_or("the tool holds no pose at the pass end")?;
        let axis = tool_axis(self.ax, self.basis, last).ok_or("the pass end stands on the axis line")?;
        let mut pts = points(l.lead, last, last - prev, axis, l.tol, false)?;
        fits(self.ax, self.basis, &pts, l.lead, l.hop)?;
        let (v, th, at) = cyl_of(self.ax, self.basis, last);
        // The move the retract or the exit makes off the lead's top:
        // a feed to the cylinder over the pass end under the retract's
        // own pose, or the exit's rapid to clearance under the air pose.
        let cyl = match rise {
            Rise::Hop(c) => Some(c),
            Rise::Exit => {
                let out = self.exit_out();
                at.is_none_or(|rho| rho < out).then_some(out)
            }
        };
        let (top, top_pose) = match cyl {
            Some(c) => {
                let top = station(self.ax, self.basis, th, v, c);
                (top, self.exit_pose(top, last).map_err(|e| e.to_string())?) // #7342: as `retract`
            }
            None => {
                let top = station(self.ax, self.basis, th, v, self.clear);
                (top, tool_axis(self.ax, self.basis, top).unwrap_or(pose))
            }
        };
        // #8079: a lead that ends off the pass end rises along the join's
        // radial onto the retract's cylinder and moves back across on it;
        // the retract's own move ends over the pass end.
        if let Some(c) = cyl {
            // The move across from `top` ends over the lead's end: run
            // back, it starts there (the rise's end) and stops one chord
            // short of `top`.
            pts.extend(self.across_to(l.lead, last, top, pts.last().copied(), c)?.into_iter().rev());
        }
        let path: Vec<Point3> = std::iter::once(last).chain(pts.iter().copied()).collect();
        self.within(l, last, &pts, &path)?;
        self.body_within(l, last, &pts, &[pose, top_pose])?; // #8079 round 4
        let mut chain = Vec::with_capacity(pts.len() + 2);
        chain.push((last, pose));
        chain.extend(pts.iter().map(|&q| (q, pose)));
        chain.push((top, top_pose));
        prove(l.model, self.r, &chain)?;
        if let Some(body) = &l.column {
            body.read((self.ax, self.basis), l.model, (self.r, l.tol), &chain, l.hop)?; // #7985
        }
        if self.keep.is_some() {
            let mut held = Vec::with_capacity(pts.len() + 1);
            held.push(last);
            held.extend_from_slice(&pts);
            self.kept_posed(&held, pose).map_err(|e| e.to_string())?;
            let end = pts.last().copied().unwrap_or(last);
            self.kept_posed(&[end, top], top_pose).map_err(|e| e.to_string())?;
        }
        Ok(LeadPlan { across: Vec::new(), pts, pose, into: false })
    }

    /// Post a planned lead: a lead-in's plunge at plunge feed, then the
    /// circle's chords at feed, every move under the one held pose. A
    /// leaned lead-in first turns to that pose in the air, about the
    /// ball centre over the pass start (#7342).
    pub(in crate::multiaxis) fn lead(&mut self, plan: &LeadPlan) -> Result<(), GenError> {
        let (feed, plunge) = (self.feed, self.plunge_feed);
        let r = self.r;
        let (held, tilted) = (self.held, self.tilted());
        let b = self.b()?;
        b.set_axis(Some(plan.pose));
        if plan.into && tilted && held != Some(plan.pose) {
            let top = super::super::retip::along(b.at(), held.unwrap_or(super::super::retip::UP), r);
            b.push(MoveKind::Rapid, tip_of(top, Some(plan.pose), r), None);
        }
        for q in &plan.across {
            // #8079: across the plunge cylinder, over the lead's start.
            b.push(MoveKind::Rapid, tip_of(*q, Some(plan.pose), r), None);
        }
        for (i, q) in plan.pts.iter().enumerate() {
            let tip = tip_of(*q, Some(plan.pose), r);
            if plan.into && i == 0 {
                b.push(MoveKind::Plunge, tip, Some(plunge));
            } else {
                b.push(MoveKind::Feed, tip, Some(feed));
            }
        }
        self.held = Some(plan.pose);
        Ok(())
    }

    /// The model's span along the axis, as `cyl_of` reads stations.
    pub(in crate::multiaxis) fn span_of(&self, facets: &[Triangle]) -> Option<(f64, f64)> {
        let v = |q| cyl_of(self.ax, self.basis, q).0;
        let (lo, hi) = facets
            .iter()
            .flat_map(|f| [f.a, f.b, f.c])
            .map(v)
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(l, h), s| (l.min(s), h.max(s)));
        (lo <= hi).then_some((lo, hi))
    }

    /// #8079: every point `pts` of a tangent arc or line lead within the
    /// stated axial span, and no move of its `path` (its moves in order,
    /// from the join on a lead-out) nearer the axis than its `join` with
    /// the pass ([`floor`], round 2's blocker).
    fn within(&self, l: LeadRead<'_>, join: Point3, pts: &[Point3], path: &[Point3]) -> Result<(), String> {
        if let Some(reach) = l.reach {
            // Past a free end, as far as the half circle that fits at the
            // join reaches (the user's ruling on #8652).
            let free = cyl_of(self.ax, self.basis, join).2.map_or(0.0, |rho| 0.5 * (l.hop - rho));
            reach.holds(l.lead, free, pts.iter().map(|&q| cyl_of(self.ax, self.basis, q).0))?;
        }
        let low = path.windows(2).map(|w| self.off_axis(w[0], w[1]));
        floor(l.lead, self.off_axis(join, join), low)
    }

    /// #8079 round 4 (S2): leaning, the body of a tangent arc or line at
    /// `pts`, held at each of `poses` (a lead-out's last move blends into
    /// the retract's pose), stands past a strict end no farther than the
    /// body of the program with the lead off does (`l.off`), or, unread,
    /// than lead-off's body at the `join` under the same poses
    /// ([`Reach::body_holds`]). Not leaning, nothing is read: the body
    /// stands about the centre as it does on the pass.
    fn body_within(&self, l: LeadRead<'_>, join: Point3, pts: &[Point3], poses: &[[f64; 3]]) -> Result<(), String> {
        let Some(reach) = l.reach else { return Ok(()) };
        let d = self.ax.dir;
        let v = |q: Point3| cyl_of(self.ax, self.basis, q).0;
        let at_join = |ks: &[(f64, f64)]| ks.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), &(lo, hi)| (a.min(v(join) - lo), b.max(v(join) + hi)));
        if !self.tilted() {
            return Ok(());
        }
        let ahead = |u: [f64; 3], s: f64| l.column.map_or(self.r, |b| b.ahead(self.r, u, scale(d, s)));
        let ks: Vec<(f64, f64)> = poses.iter().map(|&u| (ahead(u, -1.0), ahead(u, 1.0))).collect();
        let off = l.off.unwrap_or_else(|| at_join(&ks));
        reach.body_holds(l.lead, pts.iter().flat_map(|&q| ks.iter().map(move |&(lo, hi)| (v(q), lo, hi))), off)
    }

    /// The least distance from the axis line of the straight move `a`
    /// to `b` of the ball centre.
    fn off_axis(&self, a: Point3, b: Point3) -> f64 {
        let flat = |q: Point3| {
            let w = q - self.ax.origin;
            w - scale(self.ax.dir, w.dot(self.ax.dir))
        };
        let (p, d) = (flat(a), flat(b) - flat(a));
        let dd = d.dot(d);
        let t = if dd > 1e-24 { (-p.dot(d) / dd).clamp(0.0, 1.0) } else { 0.0 };
        let q = add(p, scale(d, t));
        q.dot(q).sqrt()
    }

    /// #8079: the point of the `cyl` cylinder over a tangent arc or
    /// line's far end `end`, along the radial of the `join` (from the
    /// join to `top`, the point of the cylinder over it). `None` for the
    /// half circle and where `end` stands over the join; refused where
    /// `end` stands over the cylinder.
    fn over_at(&self, lead: RotaryLead, join: Point3, top: Point3, end: Option<Point3>, cyl: f64) -> Result<Option<Point3>, String> {
        let Some(end) = end.filter(|_| matches!(lead, RotaryLead::TangentArc { .. } | RotaryLead::TangentLine { .. })) else {
            return Ok(None);
        };
        let up = top - join;
        let len = up.dot(up).sqrt();
        if !(len.is_finite() && len > 1e-12) {
            return Err("the tool comes down onto the pass from its own level".into());
        }
        let n = scale(up, 1.0 / len);
        let d = end - join;
        let side = d - scale(n, d.dot(n));
        if side.dot(side).sqrt() <= 1e-9 {
            return Ok(None);
        }
        // The radial reading `cyl` is a true radius `hypot(cyl, shift)`.
        let a = self.ax.dir;
        let w = end - self.ax.origin;
        let w = w - scale(a, w.dot(a));
        let (b, c) = (w.dot(n), w.dot(w) - cyl * cyl - self.basis.shift * self.basis.shift);
        if c > 1e-9 {
            return Err(format!("the lead's far end stands over the R {cyl:.3} mm cylinder the tool comes down from"));
        }
        let q = add(end, scale(n, -b + (b * b - c).max(0.0).sqrt()));
        Ok(q.is_finite().then_some(q))
    }

    /// #8079: the rapid across the `cyl` cylinder from `top` to the
    /// point over a tangent arc or line's far end ([`Self::over_at`]),
    /// chorded as the index chords that cylinder: the points after
    /// `top`, ending ON that point. Nothing where no move across stands.
    fn across_to(&self, lead: RotaryLead, join: Point3, top: Point3, end: Option<Point3>, cyl: f64) -> Result<Vec<Point3>, String> {
        let Some(to) = self.over_at(lead, join, top, end, cyl)? else {
            return Ok(Vec::new());
        };
        let (v0, th0, _) = cyl_of(self.ax, self.basis, top);
        let (v1, th1, _) = cyl_of(self.ax, self.basis, to);
        let dphi = (th1 - th0 + PI).rem_euclid(TAU) - PI;
        let cap = 2.0 * crate::det_trig::acos(1.0 - (ARC_FIT_TOL / turn_radius(self.basis, cyl)).min(2.0));
        let n = if cap > 1e-12 { (dphi.abs() / cap).ceil() as usize } else { 1 };
        let n = n.clamp(1, INDEX_CHORDS);
        Ok((1..=n)
            .map(|j| {
                let t = j as f64 / n as f64;
                if j == n { to } else { station(self.ax, self.basis, th0 + dphi * t, v0 + (v1 - v0) * t, cyl) }
            })
            .collect())
    }
}
