//! #8650: a 3D Pocket that is held because a straight feed crosses an arc
//! of its own level is planned a second time with those arcs known.
//!
//! The link from a dive to the pass start is proved against the points of
//! the level's passes, and the passes are walked on arcs that bow past
//! them. **The first plan is the answer** wherever the post takes it: it is
//! not asked again and not changed. Only where every finding that holds it
//! is such a crossing ([`crossed_arcs`] reads it off the finished moves) is
//! the operation made again, with its dive spots and open sides kept off
//! the arcs that were posted (`machining3d::keep_off`). The second path is
//! taken only if it is better ([`better`]): the post takes it, it brings no
//! finding and no note that the first one does not have (a finding at another
//! move and a note that names another spot are the same ones, a worse number
//! is not), and it leaves the same stock. Else the first one stays, with its
//! hold.
//!
//! Provenance: our own design (the two runs of `member`, #9212, and the
//! kept decision of `shadow`, #8351).

use super::*;
use crate::cl::{Move, MoveKind};
use crate::machining2d::PocketStrategy;
use crate::machining3d::keep_off;
use crate::stock_sim::{bull_corner, simulate, Dexel, SimOp};
use crate::tools::{Tool, ToolKind};

/// Two heights (mm) nearer than this are one plane.
const SAME_PLANE: f64 = 1e-6;
/// The grid of the compare is turned by this angle (rad), so that no wall along X, Y or a common angle lies between two rows of it.
const GRID_TURN: f64 = 0.33;
/// Surfaces of the two paths nearer than this (mm) are the same stock: the verifier's own gouge tolerance.
const SAME_STOCK: f64 = GOUGE_TOL;

/// Whether the levels of `params` can be walked on arcs that their links are not proved against:
/// off the shell, on rings or on the Adaptive plan.
fn walks_arcs(params: &OpParams) -> bool {
    matches!(params, OpParams::Pocket3D { strategy: PocketStrategy::OffsetRings | PocketStrategy::Waterline | PocketStrategy::Adaptive, shell: false, .. })
}

/// Read the world a second time for `job` and for the operation in no folder that it carries. No stock is simulated here.
pub(super) fn stage(world: &World, op: &Operation, op_name: &str, job: &mut GenJob) {
    if !walks_arcs(&op.params) {
        return;
    }
    let mut again = match crate::operation::collect_job(world, op, op_name) {
        Ok(again) => again,
        Err(why) => return tracing::warn!(op = op_name, "no second plan off the crossed arcs: {why}"),
    };
    if let (Some(first), Some(second)) = (&mut job.alone, again.alone.take()) {
        first.again = Some(second);
    }
    job.again = Some(Box::new(again));
}

/// Run `job`; where a link of it crosses an arc, run it again off the arcs and keep the better path.
pub(super) fn dispatch(mut job: GenJob) -> Result<(Toolpath, Vec<Warning>), GenError> {
    let Some(mut again) = job.again.take() else { return v2::dispatch(job) };
    let (tool, yaw) = (job.tool.clone(), job.wcs_yaw);
    if let Some(Ok(prior)) = &job.prior {
        again.prior = Some(Ok(std::sync::Arc::clone(prior)));
        again.prior_staged = None;
    }
    // `run_one` says it on the path after this; a feed that reaches it holds the post too.
    let over = again.carried_overhang.take();
    let outside = |p: &Toolpath| over.as_ref().is_some_and(|o| o.note(p, tool.diameter * 0.5).starts_with(crate::operation::CARRIED_OUTSIDE_DECLARED));
    let first = v2::dispatch(job)?;
    let Some(arcs) = to_plan_off(&first, outside) else { return Ok(first) };
    camcraft_motion::cancel::check()?;
    again.settle_prior();
    // The path is in the setup's frame; a turned work offset is planned in its own.
    let scope = keep_off::Scope::install(match yaw { Some(yw) => yw.enter_moves(&arcs), None => arcs });
    let second = v2::dispatch(*again);
    drop(scope);
    match second {
        Ok(second) if taken(&first, &second, &tool, outside) => Ok(second),
        Err(GenError::Cancelled) => Err(GenError::Cancelled),
        Err(why) => {
            tracing::warn!("the second plan off the crossed arcs is refused, the held path stays: {why}");
            Ok(first)
        }
        Ok(_) => Ok(first),
    }
}

/// A cut that stays on one plane.
fn flat(m: &Move) -> bool {
    m.kind == MoveKind::Feed && m.axis.is_none() && (m.from.z - m.to.z).abs() <= SAME_PLANE && m.arc.is_none_or(|a| a.plane.is_xy())
}

/// [`crossed_arcs`] of `first`, where no feed of it is `outside` ([`taken`]): that holds it too.
fn to_plan_off(first: &(Toolpath, Vec<Warning>), outside: impl Fn(&Toolpath) -> bool) -> Option<Vec<Move>> {
    crossed_arcs(&first.0, &first.1).filter(|_| !outside(&first.0))
}

/// The arcs on the planes where a straight feed of `path` crosses one; `None` when the post takes the path, or when anything
/// else holds it too.
fn crossed_arcs(path: &Toolpath, warns: &[Warning]) -> Option<Vec<Move>> {
    let mut planes = Vec::new();
    for w in warns.iter().filter(|w| w.blocks_post()) {
        let Warning::Crossing { moves: [a, b] } = w else { return None };
        let (a, b) = (path.moves.get(*a)?, path.moves.get(*b)?);
        if !(flat(a) && flat(b)) || a.arc.is_some() == b.arc.is_some() || (a.to.z - b.to.z).abs() > SAME_PLANE {
            return None;
        }
        planes.push(a.to.z);
    }
    let on_one = |m: &&Move| m.arc.is_some() && flat(m) && planes.iter().any(|z| (m.to.z - z).abs() <= SAME_PLANE);
    let arcs: Vec<Move> = path.moves.iter().filter(on_one).copied().collect();
    (!arcs.is_empty()).then_some(arcs)
}

/// [`better`], with no feed of `second` that is `outside`: in carried stock that the setup does not declare.
fn taken(first: &(Toolpath, Vec<Warning>), second: &(Toolpath, Vec<Warning>), tool: &Tool, outside: impl Fn(&Toolpath) -> bool) -> bool {
    !outside(&second.0) && better(first, second, tool)
}

/// Whether the `second` path of an operation is to be posted in place of the held `first` one.
fn better(first: &(Toolpath, Vec<Warning>), second: &(Toolpath, Vec<Warning>), tool: &Tool) -> bool {
    let notes = |p: &Toolpath| p.notes.iter().map(|n| no_place(n)).collect::<Vec<_>>();
    !second.1.iter().any(Warning::blocks_post)
        && no_worse(&first.1, &second.1)
        && paired(notes(&first.0), notes(&second.0), |a, b| a == b)
        && same_stock(&first.0, &second.0, tool)
}

/// Whether each of `second` has a partner of its own in `first` that it `fits`; the first partner that fits is taken.
fn paired<T>(mut first: Vec<T>, second: Vec<T>, fits: impl Fn(&T, &T) -> bool) -> bool {
    second.iter().all(|s| first.iter().position(|f| fits(f, s)).map(|k| first.remove(k)).is_some())
}

/// Whether each finding of `second` is one of `first`, at any move, with no number that is worse.
fn no_worse(first: &[Warning], second: &[Warning]) -> bool {
    let mut readings: Vec<_> = first.iter().map(reading).collect();
    // The least number that fits is taken, so that a larger one is left for a larger one.
    readings.sort_by(|(_, a), (_, b)| (a[0] + a[1]).total_cmp(&(b[0] + b[1])));
    paired(readings, second.iter().map(reading).collect(), |(kind, a), (other, b)| kind == other && b[0] <= a[0] && b[1] <= a[1])
}

/// `w` without its move and its measured numbers, and those numbers: more is worse.
fn reading(w: &Warning) -> (Warning, [f64; 2]) {
    use std::mem::take;
    let mut w = *w;
    let measured = match &mut w {
        Warning::Scallop { at, mm: n, .. }
        | Warning::BeyondReach { at, mm: n, .. }
        | Warning::FluteShort { at, depth_mm: n, .. }
        | Warning::PlungeTooDeep { at, mm: n, .. }
        | Warning::EngagementExceeded { at, measured_deg: n, .. }
        | Warning::RestMaterialLeft { at, area_mm2: n } => {
            *at = 0;
            [take(n), 0.0]
        }
        Warning::RampTooSteep { at, deg, mm, .. } => {
            *at = 0;
            [take(deg), take(mm)]
        }
        Warning::StrategyFallback { at, areas: n, .. } | Warning::EntryStandIn { at, entries: n } | Warning::StandInDive { at, dives: n } => {
            *at = 0;
            [take(n) as f64, 0.0]
        }
        Warning::PlungeIntoStock { at } | Warning::EntryNotRecommended { at, .. } => {
            *at = 0;
            [0.0; 2]
        }
        // Any other kind must be the same to the last field.
        _ => [0.0; 2],
    };
    (w, measured)
}

/// `note` with each place "(x, y)" of it left out: a dive that stands at another spot for the same reason says nothing new.
fn no_place(note: &str) -> String {
    let place = |at: &str| at.split_once(", ").is_some_and(|(x, y)| x.parse::<f64>().is_ok() && y.parse::<f64>().is_ok());
    let mut parts = note.split('(');
    let first = parts.next().unwrap_or_default().to_owned();
    parts.fold(first, |text, part| match part.split_once(')') {
        Some((at, rest)) if place(at) => text + "()" + rest,
        _ => text + "(" + part,
    })
}

/// Whether the two paths leave the same stock under the cuts that only one of them has: nothing deeper, nothing left. The
/// tool stands upright, so where every column is the same the cutter was no nearer to anything either.
///
/// The columns stand 1/32 of the tool radius apart (0.09 mm for a 6 mm tool; wider only where the cuts span over 1000 of
/// them). What lies between columns is not seen: a difference whose part past the tolerance is less than about one cell in
/// area, for example a strip 0.02 mm wide and under 1 mm long.
fn same_stock(first: &Toolpath, second: &Toolpath, tool: &Tool) -> bool {
    let (sin, cos) = GRID_TURN.sin_cos();
    let turned = |x: &mut f64, y: &mut f64| (*x, *y) = (*x * cos - *y * sin, *x * sin + *y * cos);
    let turn = |mut m: Move| {
        turned(&mut m.from.x, &mut m.from.y);
        turned(&mut m.to.x, &mut m.to.y);
        if let Some(arc) = &mut m.arc {
            turned(&mut arc.center.x, &mut arc.center.y);
        }
        m
    };
    // An arc in XZ or YZ has no such form after the turn: it is read as its chords.
    let chords = |m: &Move| match m.arc {
        Some(arc) if !arc.plane.is_xy() => m.segments3(SAME_STOCK / 10.0).into_iter().map(|(from, to)| Move { from, to, arc: None, ..*m }).collect(),
        _ => vec![*m],
    };
    let cuts = |p: &Toolpath| p.moves.iter().filter(|m| m.kind != MoveKind::Rapid).flat_map(chords).map(turn).collect::<Vec<Move>>();
    let (a, b) = (cuts(first), cuts(second));
    let only: Vec<&Move> = only_in(&a, &b).chain(only_in(&b, &a)).collect();
    if only.is_empty() {
        return true;
    }
    let r = tool.diameter * 0.5;
    let (mut lo, mut hi) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
    for m in only {
        // An arc stays within its radius of its centre.
        let round = m.arc.map(|c| (c.center, (m.from.x - c.center.x).hypot(m.from.y - c.center.y)));
        let ends = [(m.from.x, m.from.y, r), (m.to.x, m.to.y, r)];
        for (x, y, reach) in ends.into_iter().chain(round.map(|(c, rr)| (c.x, c.y, rr + r))) {
            lo = [lo[0].min(x - reach), lo[1].min(y - reach)];
            hi = [hi[0].max(x + reach), hi[1].max(y + reach)];
        }
    }
    let top = a.iter().chain(&b).map(|m| m.from.z.max(m.to.z)).fold(f64::NEG_INFINITY, f64::max) + 1.0;
    let cell = (r / 32.0).max((hi[0] - lo[0]).max(hi[1] - lo[1]) / 1000.0);
    let left = |moves: &[Move], radius: f64| {
        let mut dex = Dexel::block(lo[0], lo[1], hi[0], hi[1], top, cell).ok()?;
        let op = SimOp { moves, radius, ball: tool.kind == ToolKind::BallNose, cone: None, corner: bull_corner(tool).ok()?.map(|c| c.min(radius)) };
        simulate(&mut dex, &[op]).ok().map(|()| dex)
    };
    let no_deeper = |a: &Dexel, b: &Dexel| a.tops().zip(b.tops()).all(|(a, b)| a >= b - SAME_STOCK);
    let same = || {
        let (full_a, full_b) = (left(&a, r)?, left(&b, r)?);
        // A column beside a steep wall is cut or left by a hair of XY: there the cutter less the tolerance must cut no deeper.
        let within = |full: &Dexel, other: &Dexel, moves: &[Move]| Some(no_deeper(other, full) || no_deeper(&left(moves, r - SAME_STOCK)?, full));
        Some(within(&full_a, &full_b, &b)? && within(&full_b, &full_a, &a)?)
    };
    same().unwrap_or(false)
}

/// The moves of `a` that `b` does not have.
fn only_in<'a>(a: &'a [Move], b: &[Move]) -> impl Iterator<Item = &'a Move> {
    let key = |m: &Move| {
        let p = |q: Point3| [q.x.to_bits(), q.y.to_bits(), q.z.to_bits()];
        (p(m.from), p(m.to), m.arc.map(|c| (c.center.x.to_bits(), c.center.y.to_bits(), c.ccw)))
    };
    let have: std::collections::HashSet<_> = b.iter().map(key).collect();
    a.iter().filter(move |m| !have.contains(&key(m)))
}

#[cfg(test)]
#[path = "clear_link_tests.rs"]
mod tests;
#[cfg(test)]
#[path = "clear_link_jobs_tests.rs"]
mod jobs;
