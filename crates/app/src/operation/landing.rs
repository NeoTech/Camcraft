//! The numbers of an operation after a change of what they are made for: another tool,
//! another material, another setup, an edit of the tool, another speed.
//!
//! - A typed speed keeps its surface speed and a typed feed its feed per tooth, never
//!   above the number that was typed. One that nobody typed is that of the tool
//!   ([`super::numbers::own`]).
//! - [`follow`], outside of the open page, is that, and never above the speed and
//!   the feeds that stand there, whoever gave them. Only the numbers that the
//!   change itself states stand as stated, and no other one rises with them.
//! - The open page (`tool_change::page`) asks [`at`] alone: the user sees the result
//!   before he applies it.
//!
//! Each limit is a ceiling: the machine, the feed that the tool of a Drill or a Thread
//! states, and for a feed that was typed on another tool the chip table and the maximum
//! chip load.
//!
//! Provenance: our own law; Vc = pi D n and F = fz z n of any machining handbook.

use super::OpParams;
use super::cut_feeds::{each_feed, feeds, main_feed};
use super::numbers::{Cut, SPEED, own, usable};
use super::origins::{self, Number, NumberOrigins, Origin};
use crate::commands::tool::clamp::whole_down;
use crate::schema::Operation;
use crate::tools::Tool;
use crate::{chip_pair, cutting_rows, posting};

/// Why a typed feed is not the one of its feed per tooth.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Limit {
    /// The number that was typed.
    Typed,
    /// What the tool of a Drill or a Thread states.
    Rating,
    Machine,
    /// The chip table or the maximum chip load of a tool that it was not typed on: the
    /// tool's own feed per tooth is taken.
    Chip,
}

/// What stood beside a typed number: the speed that ran, and the tool.
#[derive(Clone, Copy)]
pub(crate) struct Stood<'a> {
    pub rpm: Option<f64>,
    pub tool: &'a Tool,
    /// It is another tool than the one of now.
    pub away: bool,
}

/// One typed feed after a change.
#[derive(Clone, Debug)]
pub(crate) struct Moved {
    pub what: &'static str,
    pub typed: f64,
    /// The feed per revolution that was typed.
    pub per: f64,
    /// The feed that keeps the feed per tooth.
    pub wanted: f64,
    pub now: f64,
    pub limit: Option<Limit>,
    /// The edges that share the feed now and when it was typed (1: per revolution).
    pub edges: (f64, f64),
    away: bool,
}

/// A typed speed on another diameter; `per`: rpm x diameter.
#[derive(Clone, Debug)]
pub(crate) struct MovedSpeed {
    pub per: f64,
    pub wanted: f64,
    pub now: f64,
}

/// An operation after a change of what its numbers are made for.
pub(crate) struct Changed {
    pub params: OpParams,
    pub spindle_rpm: Option<f64>,
    pub origins: NumberOrigins,
    pub speed: Option<MovedSpeed>,
    pub feeds: Vec<Moved>,
}

fn as_typed(exact: f64, typed: f64) -> f64 {
    if (exact - typed).abs() <= 1e-9 * typed.abs().max(1.0) { typed } else { whole_down(exact) }
}

/// The speed `rpm`, typed on the diameter `d`, on the tool of `to`.
pub(crate) fn speed_on(rpm: f64, d: f64, to: &Cut<'_>) -> Option<MovedSpeed> {
    let per = usable(rpm)? * usable(d)?;
    let wanted = as_typed(per / usable(to.tool.diameter)?, rpm);
    Some(MovedSpeed { per, wanted, now: to.hold.spindle.map_or(wanted, |top| wanted.min(top)).min(rpm) })
}

/// Do the feeds of `p` go with a spindle speed of the operation's own?
fn turns_freely(p: &OpParams, tool: &Tool) -> bool {
    posting::spins_spindle(tool.kind) && !posting::feed_depends_on_spindle(p, Some(tool.kind))
}

/// The numbers of `op` at its own speed `spindle` (`None`: that of the tool) on `to`.
/// `follow`: do the feeds that nobody typed, and do the steps, follow the tool? `stood`:
/// what stood beside each typed feed, by its row; one that has none stays as it is.
pub(crate) fn at<'a>(op: &Operation, spindle: Option<f64>, to: &Cut<'_>, follow: (bool, bool), stood: &dyn Fn(&str) -> Option<Stood<'a>>) -> Changed {
    let mut out = Changed { params: op.params.clone(), spindle_rpm: spindle, origins: op.origins.clone(), speed: None, feeds: Vec::new() };
    let its = own(&op.params, spindle, to);
    let follows = |n: &Number| op.origins.of(*n) == Origin::Given && if matches!(n, Number::Feed | Number::Plunge) { follow.0 } else { follow.1 };
    for n in origins::read(&op.params).numbers().filter(follows) {
        origins::put(&mut out.params, n, &its);
    }
    let Some(rpm) = spindle.or_else(|| to.tool_speed()).and_then(usable).filter(|_| turns_freely(&op.params, to.tool)) else { return out };
    for (what, typed) in feeds(&op.params) {
        if usable(typed).is_none() || super::numbers::is_given(op, what) {
            continue;
        }
        let Some((s, ran)) = stood(what).and_then(|s| Some((s, s.rpm.and_then(usable)?))) else { continue };
        let edges = match (to.tool.flutes, s.tool.flutes) {
            (Some(z), Some(was)) if z > 0 && was > 0 && !matches!(op.params, OpParams::Drill { .. }) => (f64::from(z), f64::from(was)),
            _ => (1.0, 1.0),
        };
        let per = typed / ran;
        let wanted = as_typed(per * rpm * edges.0 / edges.1, typed);
        let (mut now, mut limit) = (wanted, None);
        for (why, top) in [(Limit::Typed, Some(typed)), (Limit::Rating, to.rating(&op.params)), (Limit::Machine, to.hold.top_of(&op.params, what))] {
            if let Some(top) = top.filter(|t| now > *t) {
                (now, limit) = (top, Some(why));
            }
        }
        out.feeds.push(Moved { what, typed, per, wanted, now, limit, edges, away: s.away });
    }
    hold_to_the_tool(op, &out.params, &its, spindle, to, &mut out.feeds);
    each_feed(&mut out.params, |what, f| {
        if let Some(m) = out.feeds.iter().find(|m| m.what == what) {
            *f = m.now;
        }
    });
    out
}

/// The chip table and the maximum chip load of a tool, for the feeds that were typed on
/// another one. Each is judged by itself (the others at a crawl): one that is over gives
/// way to the own feed of the tool, never to a higher one. With the main feed the others
/// that belong to it give way too.
fn hold_to_the_tool(op: &Operation, params: &OpParams, its: &OpParams, spindle: Option<f64>, to: &Cut<'_>, moved: &mut [Moved]) {
    let Some(rpm) = to.speed(spindle).filter(|_| moved.iter().any(|m| m.away)) else { return };
    let main = main_feed(&op.params);
    let own_feeds = feeds(its);
    let over = |m: &Moved| {
        let mut params = params.clone();
        each_feed(&mut params, |what, f| *f = if what == m.what { m.now } else { f.min(1.0) });
        let trial = Operation { tool: to.name.to_owned(), params, spindle_rpm: spindle, ..op.clone() };
        chip_pair::phrase_in(to.material, &trial, to.tool, rpm).is_some()
    };
    let main_over = moved.iter().any(|m| m.away && m.what == main && over(m));
    let its = |what: &str| own_feeds.iter().find(|(w, _)| *w == what);
    for m in moved.iter_mut().filter(|m| m.away) {
        if !(main_over || over(m)) {
            continue;
        }
        // A feed that no tool states takes that of the main feed.
        let stated = if matches!(m.what, "feed" | "plunge feed") { its(m.what) } else { its(main) };
        if let Some((_, top)) = stated.filter(|(_, top)| m.now > *top) {
            (m.now, m.limit) = (*top, Some(Limit::Chip));
        }
    }
}

/// The operation `now` after a change that made `to` of `from`, where `was` stood; outside
/// of the open page. What differs between `was` and `now` and what `stated` names (names in
/// the file) was given by the change itself. `steps`: the tool or the material is another one.
#[must_use]
pub(crate) fn follow(was: &Operation, now: &Operation, from: &Cut<'_>, to: &Cut<'_>, steps: bool, stated: &[String]) -> Changed {
    let same_kind = was.params.kind() == now.params.kind();
    let mut given: Vec<String> = stated.to_vec();
    if same_kind {
        given.extend(origins::differing(&was.params, &now.params));
    }
    let ran = was.spindle_rpm.or(was.origins.ran).or_else(|| from.tool_speed());
    let speed_given = was.spindle_rpm != now.spindle_rpm || given.iter().any(|w| w == SPEED);
    let stood = |_: &str| Some(Stood { rpm: ran, tool: from.tool, away: from.name != to.name });
    let free = !speed_given && turns_freely(&now.params, to.tool) && !crate::cutting_turn::css_op(&now.params);
    let mut speed = None;
    let mut spindle = now.spindle_rpm.filter(|_| posting::spins_spindle(to.tool.kind));
    let of_a_tool = spindle.is_none() || now.origins.held_speed;
    if free && of_a_tool {
        // The tool gives a higher speed that nobody stated: the operation keeps the one that
        // it had.
        let stated = spindle.is_none() && states_its_speed(from, to);
        spindle = ran.filter(|ran| !stated && to.tool_speed().is_some_and(|its| its > ran + 1e-6));
    } else if let Some(rpm) = spindle.filter(|_| free && !feeds(&now.params).is_empty()) {
        speed = speed_on(rpm, from.tool.diameter, to);
        spindle = speed.as_ref().map_or(Some(rpm), |m| Some(m.now));
    }
    let mut out = at(now, spindle, to, (true, steps || !same_kind), &stood);
    out.speed = speed;
    (out.origins.ran, out.origins.held_speed) = (None, spindle.is_some() && of_a_tool && !speed_given);
    hold_down(&mut out, &now.params);
    if !same_kind && let Some(top) = main_of(&was.params) {
        // A feed that the kind of before did not have.
        let had = feeds(&was.params);
        each_feed(&mut out.params, |what, f| *f = f.min(had.iter().find(|(w, _)| *w == what).map_or(top, |(_, v)| *v)));
    }
    origins::copy(&mut out.params, &now.params, Some(&given));
    out
}

fn main_of(p: &OpParams) -> Option<f64> {
    let main = main_feed(p);
    feeds(p).into_iter().find(|(what, _)| *what == main).map(|(_, v)| v)
}

/// Does the change from `from` to `to` state the speed that the tool gives now? It does
/// where the row in force, of the same material, has another speed than it had, and not
/// where another row is in force because the material changed or a row went.
fn states_its_speed(from: &Cut<'_>, to: &Cut<'_>) -> bool {
    let row = |tool: &Tool, m| cutting_rows::row_in(tool, m).filter(|r| r.material == m).map(|r| r.rpm);
    let key = cutting_rows::row_in(to.tool, to.material).and_then(|r| r.material);
    from.name == to.name && from.material == to.material && row(from.tool, key) != row(to.tool, key)
}

/// No feed of `out` is higher than in `top`. The feeds that a tool does not give count as
/// typed, and [`at`] raises none of those. The steps are no matter of this rule.
fn hold_down(out: &mut Changed, top: &OpParams) {
    for n in [Number::Feed, Number::Plunge] {
        let (Some(now), Some(stood)) = (origins::number(&out.params, n), origins::number(top, n)) else { continue };
        if now > stood {
            origins::set(&mut out.params, n, stood);
        }
        // A feed under 1 mm/min that the program made is not the user's: the post names it.
        if stood >= 1.0 && now < 1.0 {
            out.origins.set(n, Origin::Given);
        }
    }
}
