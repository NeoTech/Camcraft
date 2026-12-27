//! The places of the program where an operation itself is not cut (#9280, #9299, #9356).
//!
//! A pattern folder can cut on more than one block. So a place where only an operation ahead of another folder cuts shows that a
//! block can stand there. That is so for an operation with copies of its own, and for one that is cut at its own place only.
//! An operation of another folder that comes later shows its blocks too: they stand from the start of the program ([`shown_later`]).
//! That goes on in each later setup that carries the stock on: its folders are read back through the turns of the carry (#9356).
//!
//! Provenance: our own document model of the pattern folders (#3012).

use flecs_ecs::prelude::{EntityViewGet, World};

use super::across::{Chain, chain_of};
use super::ahead::Ahead;
use super::copies::{Placing, V, back, near, turned, turns_after};
use super::plate::in_one_block;
use crate::stock_sim::CarryTurn;
use crate::stock_sim::carry::{Entry, entry};

/// `a` is in the program with a path, so a block can stand at each of its places. `Ahead::cut` is less: it is false too for a tool that
/// gets no credit for what it cut (`credit::of`: a T-slot cutter), and for an operation whose copy 1 is off (#9101).
pub(super) fn shows(world: &World, a: &Ahead) -> bool {
    let posted = || {
        let e = crate::model::find_by_name(world, &a.name)?;
        crate::model::operation_of(world, &e).filter(|op| !op.suppressed)?;
        e.entity_view(world).try_get::<&crate::schema::Toolpath>(|t| !t.path.moves.is_empty())
    };
    a.cut || posted().unwrap_or(false)
}

/// Where the operations ahead of the other folders are, in the frame of the operation: those that `takes` accepts. With each place,
/// is it one of the first setup? No part is narrower there than the uncut block.
pub(super) fn cut_ahead(p: &Placing, chain: &Chain, turns: &[Vec<CarryTurn>], takes: impl Fn(&Ahead) -> bool) -> Vec<(V, bool)> {
    let ops = chain.segments.iter().zip(turns).enumerate().flat_map(|(i, (s, t))| s.ops.iter().map(move |a| (a, t, i == 0)));
    ops.filter(|(a, ..)| takes(a) && !p.with(a)).flat_map(|(a, t, first)| p.places(a).into_iter().map(move |v| (turned(t, v), first))).collect()
}

/// The places of [`cut_ahead`] and of [`shown_later`] where `name` is not cut itself.
///
/// # Errors
/// As [`chain_of`].
pub(crate) fn places_of_others(world: &World, name: &str, setup: Option<&str>) -> Result<Vec<V>, String> {
    let p = Placing::of_each(world, name);
    if p.no_others() {
        return Ok(Vec::new());
    }
    let chain = chain_of(world, name, setup, false)?;
    let ahead = cut_ahead(&p, &chain, &turns_after(&chain), |a| shows(world, a));
    Ok(elsewhere(&p, ahead.into_iter().map(|(v, _)| v).chain(shown_later(world, &p, name, &chain)).collect()))
}

/// The places where the operations after `name` cut, those of the other folders, and where `name` is not cut itself (#9299): in its
/// setup, and in each later one that carries this stock on (#9356), in the frame of `name`.
/// A block stands from the start of the program, whatever operation shows it. Only the place counts: what a later one cuts is not gone
/// yet. It needs no path: the folder has its places already, and a program is not posted while one of its operations has no path.
///
/// Where the stock is a box of the setup's own, a place on the first block is known and left out here, for each reader and each stamp:
/// so a later folder on one plate makes no operation out of date. For each other stock the reader has the proof.
pub(super) fn shown_later(world: &World, p: &Placing, name: &str, chain: &Chain) -> Vec<V> {
    if p.no_others() {
        return Vec::new();
    }
    let mut ops = crate::setup::operation_order(world).into_iter().skip_while(|(n, _)| n != name);
    let setup_of = |op: &crate::schema::Operation| crate::setup::effective(world, op.setup.as_deref());
    let Some(own) = ops.next().and_then(|(_, e)| crate::model::operation_of(world, &e)).map(|op| setup_of(&op)) else { return Vec::new() };
    let mut places = Vec::new();
    // The operations of one setup stand together, so its way is asked one time.
    let mut way = (own.clone(), Some(Vec::new()));
    for (n, e) in ops {
        let shifts = p.places_in_others(&n);
        let Some(op) = crate::model::operation_of(world, &e).filter(|op| !op.suppressed && !shifts.is_empty()) else { continue };
        let setup = setup_of(&op);
        if way.0 != setup {
            way = (setup.clone(), carried_on(world, own.as_deref(), setup.as_deref()));
        }
        if let Some(turns) = &way.1 {
            places.extend(shifts.iter().map(|v| if turns.is_empty() { *v } else { back(turns, *v).map(level) }));
        }
    }
    let own_box = Some(own.as_deref()).filter(|s| !chain.crosses() && !crate::setup_stock::uses_carried_stock(world, *s));
    let plate = own_box.filter(|s| crate::stock_sim::stock_box_xy(world, *s).is_some()).and_then(|s| crate::stock_sim::stock_bounds(world, s));
    // Two boxes that are not one stand at least one box apart along an axis. A turned setup can have its copies along Z of this one.
    let on_the_first = |v: &V| plate.is_some_and(|(lo, hi)| in_one_block(*v, [lo.x, hi.x, lo.y, hi.y]) && in_one_block([v[2], 0.0, 0.0], [lo.z, hi.z, 0.0, 1.0]));
    places.retain(|v| !on_the_first(v));
    elsewhere(p, places)
}

/// The turns that the stock takes from setup `own` into the later setup `to`. None where it does not go there as it is: a setup on the
/// way has a stock of its own, or the carry is refused.
///
/// The way of the program sim is one step where that gives the same stock ([`crate::stock_sim::route`]). For a setup that is turned back
/// into the hold of `own` that step is a clip, and the stock goes there from setup to setup. So each of the two ways shows the block.
fn carried_on(world: &World, own: Option<&str>, to: Option<&str>) -> Option<Vec<CarryTurn>> {
    turns_through(world, own, &crate::stock_sim::route::route(world, own, to)).or_else(|| {
        let names = crate::setup::names(world);
        let at = |setup: Option<&str>| names.iter().position(|n| Some(n.as_str()) == setup);
        let way: Vec<_> = names.get(at(own)? + 1..=at(to)?)?.iter().cloned().map(Some).collect();
        turns_through(world, own, &way)
    })
}

/// The turn into each setup of `way`, from `own` on. None if one of them is not a carry.
fn turns_through(world: &World, own: Option<&str>, way: &[Option<String>]) -> Option<Vec<CarryTurn>> {
    let from = std::iter::once(own).chain(way.iter().map(Option::as_deref));
    from.zip(way).map(|(from, to)| if let Ok(Entry::Carry(turn)) = entry(world, from, to.as_deref()) { Some(turn) } else { None }).collect()
}

/// A turn leaves float noise where the shift has no part along an axis, and a place on the level of the first one must be on it.
fn level(v: f64) -> f64 {
    if near([v, 0.0, 0.0], [0.0; 3]) { 0.0 } else { v }
}

/// Each of `places` one time, less the ones where the operation itself is cut.
fn elsewhere(p: &Placing, mut places: Vec<V>) -> Vec<V> {
    places.retain(|v| !near(*v, [0.0; 3]) && !p.own.iter().any(|(_, c)| near(*c, *v)));
    places.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    places.dedup_by(|a, b| near(*a, *b));
    places
}
