//! #10144: the stock comes round a fixture that stands still. [`super::castings::cuts_unread`]
//! reads a fixture that comes into the stock; here the stock moves, turns or gets another
//! shape. The gouge check reads no fixture, and the strike check of a setup reads the
//! fixtures of that setup only. So a step that puts the stock round a fixture of another setup
//! asks each operation that cuts this stock, also when its places are on the part. The stock is
//! read as the step leaves it, as the fixture is there (#10111). `SetStock` puts a new solid
//! there, and a pick of the stock source, a link or the delete of a setup gives the operation
//! the block of another setup: the same question (#10166).
//! Provenance: our own fixture and setup frame laws.

use flecs_ecs::prelude::World;

use super::block::{Next, answers, origin_in};
use super::bodies::{Stocks, is_workholding, sources, standing_stocks};
use super::castings::made_from;
use super::in_block::{Moved, sinks};
use super::tag::carried_turn;
use super::version::{Placed, rows, tag_of};
use crate::fixture_clash::place;
use crate::geometry::Triangle;
use crate::schema::{Location, Operation};
use crate::setup_align::{compose, inverse, stored};
use crate::stock::StockShape;
use crate::{model, setup};

/// A stock that a step changes: its name, and its solid after the step, as the setup that has
/// the stock holds it.
pub(in crate::commands) type Left = (String, Vec<Triangle>);

/// The stocks that are made from the body `name`, when it gets the shape `new`. The update
/// writes the shape into each of them and moves none.
pub(super) fn reshaped(world: &World, name: &str, new: Moved) -> Vec<Left> {
    let Moved::Shape(tris, _) = new else { return Vec::new() };
    let copies = model::named_entities(world).into_iter().filter(|(stock, _)| made_from(world, stock).is_some_and(|source| source == name));
    copies.map(|(stock, e)| {
        let at = model::transform_of(world, &e).unwrap_or_default();
        (stock, tris.iter().map(|t| place(*t, at)).collect())
    })
    .collect()
}

/// Whether one of the stocks that the step changes is under the operation, with a fixture of
/// another setup in it then.
pub(super) fn comes_round(world: &World, op: &Operation, left: &[Left]) -> bool {
    left.iter().any(|stock| is_round(world, op, stock, made_from(world, &stock.0).as_deref()))
}

/// The operations that ask because `SetStock` gives the stock `name` this `shape`, with its
/// solid `block` at the place `at` (#10166). The world has the old stock still, or none.
pub(in crate::commands) fn stated(world: &World, name: &str, shape: &StockShape, block: &[Triangle], at: Location) -> Placed {
    let stock = (name.to_owned(), block.iter().map(|t| place(*t, at)).collect());
    let source = if let StockShape::FromModel { source } = shape { Some(source.as_str()) } else { None };
    rows(world, |op| is_round(world, op, &stock, source))
}

/// Whether the stock is under the operation, with a fixture of another setup in it. `source` is
/// the model that the stock is made from after the step. A setup can take the stock of a setup
/// that has none yet: then [`standing_stocks`] does not name it.
fn is_round(world: &World, op: &Operation, stock: &Left, source: Option<&str>) -> bool {
    let declared = op.setup.as_deref();
    let turn = carried_turn(world, declared, &stock.0);
    let under = || {
        let (own, second) = standing_stocks(world, declared);
        own == stock.0 || second.as_ref() == Some(&stock.0)
    };
    (turn.is_some() || under()) && holds_unread(world, op, stock, source, turn.unwrap_or_default())
}

/// The same for a turn of setups, in the step of the setup `name`. `left` is its own stock after
/// the turn, when that goes along. A setup can take the block of the setup before it, or begin
/// to take it by the turn: then the block turns with the setup, and the fixture stands still.
pub(super) fn turns_round(world: &World, op: &Operation, name: &str, next: &Next, left: Option<&Left>) -> bool {
    let declared = op.setup.as_deref();
    if !answers(world, op, name, next) {
        return false;
    }
    let (Some((from, _)), Some((to, _)), Some(target)) = (origin_in(world, declared, &Next::default()), origin_in(world, declared, next), setup::effective(world, declared)) else { return false };
    // A setup that stands still sees its block as before, unless it takes another one now.
    let turned = setup::belongs(world, declared, name);
    if !turned && from == to {
        return false;
    }
    if to == target && let Some(stock) = left.filter(|_| turned) {
        return holds_unread(world, op, stock, made_from(world, &stock.0).as_deref(), Location::default());
    }
    if to == target && from == to {
        return false;
    }
    takes_round(world, op, (&target, &to), next)
}

/// Whether a fixture of another setup is in the block of the setup `to`, as the setup `target` of
/// the operation takes it after the change.
pub(super) fn takes_round(world: &World, op: &Operation, (target, to): (&str, &str), next: &Next) -> bool {
    let stock = setup::stock_entity_name(world, Some(to));
    let Some(block) = model::find_by_name(world, &stock).and_then(|e| model::world_facets(world, &e)) else { return false };
    // The world has the block as its setup holds it now.
    let pose = compose(stored(world, to).unwrap_or_default(), inverse(next.held(world, target).unwrap_or_default()));
    let source = made_from(world, &stock);
    holds_unread(world, op, &(stock, block.to_vec()), source.as_deref(), if to == target { Location::default() } else { pose })
}

/// Whether the solid of a fixture of another setup than that of the operation is in the stock.
/// `turn` puts the fixture, which stands in the setup of the operation, into the setup that has
/// the stock. A vise or a plate of CamCraft is no part. An operation on the fixture itself, or
/// on a stock that is made from it, cuts it on purpose.
fn holds_unread(world: &World, op: &Operation, (_, block): &Left, source: Option<&str>, turn: Location) -> bool {
    let from = sources(world, op, Stocks::All);
    let here = setup::effective(world, op.setup.as_deref());
    model::model_entities(world).into_iter().any(|(name, e)| {
        model::is_fixture(world, &e)
            && setup::effective(world, tag_of(world, &e).as_deref()) != here
            && source != Some(name.as_str())
            && from.iter().any(|n| *n != name)
            && !is_workholding(world, &name)
            && model::world_facets(world, &e).is_some_and(|solid| sinks(&solid.iter().map(|t| place(*t, turn)).collect::<Vec<_>>(), block))
    })
}
