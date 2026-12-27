//! Thread on the V2 path planner (#4890): for each start, pass and level one
//! helix on the thread, with an arc into it and an arc out of it on which the
//! tooth stays in the same groove. The moves are the judge (`check`): the hand
//! and the phase of the groove, the depth, the floor and the whole length of
//! the thread are read off them. What does not hold is refused by name; the
//! old planner is never called.
//! Provenance: our own design record `docs/decisions/4890-v2-thread.md`;
//! helical-interpolation thread milling as in Machinery's Handbook, "Thread
//! milling", and Smid, "CNC Programming Handbook"; the inscribed-angle theorem
//! (Euclid III.20) for the arc from the axis of a hole.

use std::f64::consts::{FRAC_PI_2, TAU};

use super::super::face::GenError;
use super::super::thread_depth_law::{short_note, tip_floor};
use super::super::v2_shared::refused;
use super::{ThreadHole, ThreadParams};
use crate::cl::{MoveKind, PathBuilder, Toolpath, lattice};
use crate::geo2d::Point2;
use crate::geometry::Point3;

#[path = "thread_v2_check.rs"]
mod check;

/// The text that leads each refusal that names a feature.
pub const V2_THREAD: &str = "V2 thread";
/// The fewest and the most pieces of the arc beside a boss: each one ends on
/// the groove, and a steeper lead gets more of them ([`boss_lead_pieces`]).
const BOSS_LEAD_PIECES: std::ops::RangeInclusive<u32> = 16..=512;
/// The most turns, or levels of a multi-form mill, on one feature.
const MAX_TURNS: f64 = 10_000.0;

fn refuse(what: &str) -> GenError {
    refused(V2_THREAD, what)
}

/// One radial pass: the radius of its centre circle, and the feeds of the tool
/// centre on the helix and on the arcs in and out.
struct Pass {
    rho: f64,
    feed: f64,
    lead_feed: f64,
}

struct Pen<'a> {
    b: PathBuilder,
    p: &'a ThreadParams,
    x: &'a ThreadHole,
    r: f64,
    /// +1: the tool goes round counter-clockwise.
    sense: f64,
    /// +1: the helix rises as the tool goes round.
    up: f64,
    /// The angle of this start about the axis.
    start: f64,
}

impl Pen<'_> {
    /// The point `(along, side)` of the frame of this start: `along` is the
    /// radius on which the tool joins the helix, `side` is in the direction
    /// of the orbit.
    fn place(&self, along: f64, side: f64) -> Point2 {
        let ((s, c), side) = (self.start.sin_cos(), side * self.sense);
        Point2::new(self.x.xy.x + along * c - side * s, self.x.xy.y + along * s + side * c)
    }

    fn line(&mut self, kind: MoveKind, to: Point2, z: f64, feed: Option<f64>) {
        self.b.push(kind, Point3::new(lattice(to.x), lattice(to.y), lattice(z)), feed);
    }

    fn arc(&mut self, to: Point2, z: f64, feed: f64, center: Point2, ccw: bool) {
        self.b.push_arc(MoveKind::Feed, Point3::new(lattice(to.x), lattice(to.y), lattice(z)), Some(feed), center, ccw);
    }

    /// Where the tool stands before (`side` -1) and after (+1) a pass: on the
    /// axis of a hole, or one tool radius outside the helix of a boss.
    fn station(&self, q: &Pass, side: f64) -> Point2 {
        if self.p.external { self.place(q.rho + self.r, side * self.r) } else { self.place(0.0, 0.0) }
    }

    /// The arc between the station and the helix. `z` is the height of the
    /// groove where the tool joins or leaves the helix. The tooth is in the
    /// groove at each end of each piece: the height follows the angle about
    /// the axis. In a hole that is true along the whole arc: the half circle
    /// from the axis turns twice as fast about its own centre.
    fn lead(&mut self, q: &Pass, z: f64, side: f64) {
        let ccw = (self.sense > 0.0) != self.p.external;
        let turn = self.up * self.p.lead();
        let rise = |angle: f64| z + turn * angle / TAU;
        if !self.p.external {
            let center = self.place(0.5 * q.rho, 0.0);
            let (to, angle) = if side < 0.0 { (self.place(q.rho, 0.0), 0.0) } else { (self.place(0.0, 0.0), FRAC_PI_2) };
            return self.arc(to, rise(angle), q.lead_feed, center, ccw);
        }
        let (out, center) = (q.rho + self.r, self.place(q.rho + self.r, 0.0));
        let pieces = boss_lead_pieces(self.r, q.rho, self.p.lead());
        for i in 1..=pieces {
            let done = f64::from(i) / f64::from(pieces);
            let turn = FRAC_PI_2 * if side < 0.0 { 1.0 - done } else { done };
            let (along, across) = (out - self.r * turn.cos(), side * self.r * turn.sin());
            self.arc(self.place(along, across), rise(across.atan2(along)), q.lead_feed, center, ccw);
        }
    }

    /// One pass of one level: `zs` is the low end of its full-depth helix.
    fn ride(&mut self, q: &Pass, zs: f64, turns: u32) {
        let ze = zs + f64::from(turns) * self.p.lead();
        let (z1, z2) = if self.up > 0.0 { (zs, ze) } else { (ze, zs) };
        let z0 = z1 - self.up * self.p.lead() * lead_angle(self.p, q.rho) / TAU;
        // Down to the pass beside the wall, in air: a feed, never a rapid.
        let (from, here) = (self.station(q, -1.0), self.b.at().z);
        self.line(MoveKind::Feed, from, here, Some(self.p.feed));
        self.line(MoveKind::Feed, from, z0, Some(self.p.plunge_feed));
        self.lead(q, z1, -1.0);
        for j in 1..=2 * turns {
            let z = z1 + (z2 - z1) * f64::from(j) / f64::from(2 * turns);
            let along = if j % 2 == 1 { -q.rho } else { q.rho };
            self.arc(self.place(along, 0.0), z, q.feed, self.x.xy, self.sense > 0.0);
        }
        self.lead(q, z2, 1.0);
    }

    /// From the last station of one start to the first one of the next start
    /// of a boss: out to its circle, then round the boss, never across it.
    fn round_to(&mut self, to: Point2) {
        let (here, c) = (self.b.at(), self.x.xy);
        let (from, far) = ((here.x - c.x).hypot(here.y - c.y), (to.x - c.x).hypot(to.y - c.y));
        if from > 0.0 {
            let s = far / from;
            self.line(MoveKind::Feed, Point2::new(c.x + (here.x - c.x) * s, c.y + (here.y - c.y) * s), here.z, Some(self.p.feed));
        }
        self.arc(to, here.z, self.p.feed, c, self.sense > 0.0);
    }
}

/// The pieces of the arc of radius `r` beside a boss. The height is even along
/// a piece, and the groove follows the angle about the axis: the tooth is off
/// the groove between the ends, by a length that grows with the lead. The
/// pieces are doubled until that is at most half of what the judge permits. At
/// the most pieces the judge still reads the path and refuses it by name.
fn boss_lead_pieces(r: f64, rho: f64, lead: f64) -> u32 {
    let angle = |turn: f64| (r * turn.sin()).atan2(rho + r - r * turn.cos());
    let off = |n: u32| {
        let at = |i: f64| angle(FRAC_PI_2 * i / f64::from(n));
        let mid = |i: u32| at(f64::from(i) + 0.5) - 0.5 * (at(f64::from(i)) + at(f64::from(i + 1)));
        (0..n).map(|i| mid(i).abs()).fold(0.0, f64::max) * lead / TAU
    };
    let mut n = *BOSS_LEAD_PIECES.start();
    while n < *BOSS_LEAD_PIECES.end() && off(n) > 0.5 * check::OFF_GROOVE {
        n *= 2;
    }
    n
}

/// The angle about the axis between the station and the helix.
fn lead_angle(p: &ThreadParams, rho: f64) -> f64 {
    let r = 0.5 * p.tool_diameter;
    if p.external { r.atan2(rho + r) } else { FRAC_PI_2 }
}

/// The largest angle about the axis on the way between the station and the
/// helix. Beside a boss the line of sight from the axis touches the arc
/// before its end, so this is more than [`lead_angle`].
fn lead_reach(p: &ThreadParams, rho: f64) -> f64 {
    let r = 0.5 * p.tool_diameter;
    if p.external { (r / (rho + r)).asin() } else { FRAC_PI_2 }
}

/// The passes of one feature. The stated feed is the feed of the tooth: the
/// centre goes slower inside a hole and faster round a boss.
fn passes(p: &ThreadParams, x: &ThreadHole) -> Result<Vec<Pass>, GenError> {
    let r = 0.5 * p.tool_diameter;
    let made: Vec<Pass> = p
        .passes
        .depths(p.depth(), p.infeed)
        .into_iter()
        .map(|depth| {
            let (rho, orbit, lead) = if p.external {
                let rho = x.radius + r - depth;
                (rho, rho / (rho - r), 0.5)
            } else {
                let rho = x.radius - r + depth;
                (rho, rho / (rho + r), rho / (rho + 2.0 * r))
            };
            let feed = |share: f64| (p.feed * share * 1000.0).round() / 1000.0;
            Pass { rho, feed: feed(orbit), lead_feed: feed(lead) }
        })
        .collect();
    let fit = |q: &Pass| [q.rho, q.feed, q.lead_feed].iter().all(|v| v.is_finite() && *v > 0.0);
    if made.is_empty() || !made.iter().all(fit) {
        return Err(refuse("is refused: a pass has no circle or no feed"));
    }
    Ok(made)
}

/// The turns of each level, and the low ends of the full-depth helix of each
/// level from the bottom up. A single-form mill winds through the thread in
/// one level; a multi-form mill does one turn for each stack of its rows.
fn levels(p: &ThreadParams, zs: f64, top: f64) -> Result<(u32, Vec<f64>), GenError> {
    let stack = if p.rows == 1 { p.lead() } else { f64::from(p.rows) * p.pitch };
    let n = ((top - zs) / stack - 1e-9).ceil().max(1.0);
    if !(n.is_finite() && n <= MAX_TURNS) {
        return Err(refuse("is refused: the thread needs more turns than the planner makes (10000)"));
    }
    let n = n as u32;
    Ok(if p.rows == 1 { (n, vec![zs]) } else { (1, (0..n).map(|k| zs + f64::from(k) * stack).collect()) })
}

/// The V2 path of a Thread operation: its features in the order given.
pub fn thread_v2(p: &ThreadParams) -> Result<Toolpath, GenError> {
    p.validate()?;
    let sense = if p.ccw() { 1.0 } else { -1.0 };
    let up = if p.rising() { 1.0 } else { -1.0 };
    let mut path = Toolpath::new(Vec::new());
    let (mut cut, mut entry) = (0.0_f64, 0.0_f64);
    let mut here = Point3::new(0.0, 0.0, p.clearance_z);
    for (i, x) in p.holes.iter().enumerate() {
        crate::cancel::check_inner()?;
        let passes = passes(p, x)?;
        let Some(first) = passes.first() else { return Err(refuse("is refused: a thread has no pass")) };
        let floor = tip_floor(p, x);
        // Each pass joins the helix at one height, so that each one deepens
        // the groove of the pass before it.
        let lead_z = passes.iter().map(|q| p.lead() * lead_reach(p, q.rho) / TAU).fold(0.0, f64::max);
        let (turns, lows) = levels(p, floor + lead_z, x.top_z)?;
        let run_out = lows.last().copied().unwrap_or(floor) + f64::from(turns) * p.lead() + lead_z;
        if run_out > p.link_z() + 1e-9 {
            return Err(GenError::invalid_at(
                format!("{V2_THREAD} is refused: the thread at ({}, {}) runs out {run_out:.3} mm high, above the {} mm retract plane - raise the plane", x.xy.x, x.xy.y, p.link_z()),
                Point3::new(x.xy.x, x.xy.y, x.top_z),
            ));
        }
        let rapid_z = p.r_z.unwrap_or(x.top_z).max(x.top_z).max(run_out);
        let b = if i == 0 { PathBuilder::approached(here) } else { PathBuilder::new(here) };
        let mut pen = Pen { b, p, x, r: 0.5 * p.tool_diameter, sense, up, start: 0.0 };
        let at = pen.station(first, -1.0);
        pen.line(MoveKind::Rapid, at, if i == 0 { p.clearance_z } else { p.link_z() }, None);
        pen.line(MoveKind::Rapid, at, rapid_z, None);
        for k in 0..p.passes.starts.max(1) {
            pen.start = TAU * f64::from(k) / f64::from(p.passes.starts.max(1));
            if k > 0 && p.external {
                let to = pen.station(first, -1.0);
                pen.round_to(to);
            }
            for q in &passes {
                // The levels in the direction of the helix.
                for j in 0..lows.len() {
                    let j = if up > 0.0 { j } else { lows.len() - 1 - j };
                    pen.ride(q, lows[j], turns);
                }
            }
        }
        let end = pen.b.at();
        let end = Point2::new(end.x, end.y);
        pen.line(MoveKind::Feed, end, rapid_z, Some(p.feed));
        pen.line(MoveKind::Rapid, end, p.link_z(), None);
        if i + 1 == p.holes.len() {
            pen.line(MoveKind::Rapid, end, p.clearance_z, None);
        }
        here = pen.b.at();
        let feature = pen.b.finish();
        check::holds(&feature, p, x, floor)?;
        let (e, c) = check::contact(&feature, p, x)?;
        (entry, cut) = (entry.max(e), cut.max(c));
        path.moves.extend(feature.moves);
    }
    if !path.all_finite() || !path.is_chained() {
        return Err(refuse("is refused: the threads do not make one path"));
    }
    path.notes.push(format!(
        "{V2_THREAD}: measured {cut:.1} deg of tool contact in the cut and {entry:.1} deg on the arc in; a Thread has no engagement limit, its load is set by the infeed ({} mm)",
        p.infeed
    ));
    // #9122: a thread with less than one whole turn says so.
    path.notes.extend(short_note(p));
    Ok(path)
}

#[cfg(test)]
#[path = "thread_v2_tests.rs"]
mod tests;
