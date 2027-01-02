//! #8908: can the setup probe go down from a raised clearance to its touch? It is
//! raised only when no block that stands is over the touch, or in the way of the shank,
//! the holder and the spindle. Where one is, the clearance stays, and the post refuses the first
//! rapid as it does with no raise.
//!
//! **A block stands, uncut.** One thing alone takes material away: the stock that the
//! user declared for the setup of the probe, or for the setup that this stock comes
//! from, over its own outline ([`declared`]). No cut, no simulated stock, no other stock
//! between and no copy that nobody edited does. That refuses a raise now and then, and
//! the post is then the one of `main`.
//!
//! The blocks are the ones of the law: the stock that the setup takes, what stands round
//! an own stock ([`super::standing_top`]) and the copies of the pattern folders
//! ([`super::blocks_beside`]). A block of a setup with no operation counts too (#9357):
//! the post gives only a note for it. What cannot be read is not clear.
//!
//! **A spindle that the machine does not state** has no size here, and is never read as
//! clear: it can reach each block, so no block that stands may be higher than the place
//! where it begins ([`unstated_from`]).
//!
//! Provenance: our own design over our own stock laws.

use camcraft_motion::cancel;
use flecs_ecs::prelude::World;

use super::GenError;
use super::standing_top::{blocks, corners_of};
use crate::commands::setup_probe::room::TOUCHES;
use crate::fixture_housing::{HousingGap, gap_of, housing_of};
use crate::geometry::{Aabb, Point3, Triangle, transform_point};
use crate::machine::Machine;
use crate::operation::SrcRef;
use crate::setup_stock::{self, StockSource};
use crate::tools::Tool;

#[path = "probe_way_parts.rs"]
mod parts;
use parts::{Outline, Parts};

/// The way of the probe: straight down from `start` over `touch`, and at most to `low`.
pub(super) struct Way {
    pub touch: Point3,
    pub low: f64,
    pub start: f64,
}

/// Is the way clear? Only for a probe of the stock: one that is pointed at a part stands beside
/// a body that is not read here. Read as the law is: with no pattern folder first, and then with the copies, where they add a block.
///
/// # Errors
/// [`GenError::Cancelled`]: a read that a cancel cut short is no answer.
pub(super) fn is_clear(world: &World, op_name: &str, setup: Option<&str>, tool: &Tool, way: &Way) -> Result<bool, GenError> {
    if !crate::model::find_by_name(world, op_name).and_then(|e| crate::model::operation_of(world, &e)).is_some_and(|op| op.src == SrcRef::Stock) {
        return Ok(false);
    }
    let read = || clear(world, op_name, setup, tool, way).map(|found| found.unwrap_or(false));
    let alone = crate::rest::same_as_alone(world, op_name, setup) && crate::rest::blocks_past_the_first(world, op_name, setup) == Ok(Vec::new());
    let free = crate::rest::as_alone(read)? && (alone || read()?);
    cancel::check_inner()?;
    Ok(free)
}

/// `None`: a block cannot be read.
fn clear(world: &World, op_name: &str, setup: Option<&str>, tool: &Tool, way: &Way) -> Result<Option<bool>, GenError> {
    let Some(into) = crate::setup::effective(world, setup) else { return Ok(None) };
    let found = blocks(world, op_name, &into);
    if found.iter().filter(|b| !b.read).flat_map(|b| b.corners).any(|p| p.z > way.start - crate::verify::POSTED_ROUNDING) {
        return Ok(Some(false));
    }
    let machine = crate::machine::of_setup(world, setup).1;
    let spindle = (housing_of(machine.as_ref()).map(|(radius, _)| radius), |nose| unstated_from(machine.as_ref(), nose));
    let parts = Parts::of(tool, (way.touch, way.touch.z + TOUCHES, way.low), spindle);
    let takes = setup_stock::uses_carried_stock(world, setup);
    // An own stock stands at the touch. The touch is on its top, or in it where a cut left less.
    if !takes {
        let Some(own) = facets(world, &into, &into) else { return Ok(None) };
        for (n, f) in own.iter().enumerate() {
            cancel::check_every(n, 1023)?;
            if parts.hit(&[f.a, f.b, f.c], None) {
                return Ok(Some(false));
            }
        }
    }
    let order = crate::setup::names(world);
    let last = declared(world, &into);
    let outline = last.as_deref().and_then(|at| facets(world, at, &into)).map(Outline::of);
    let taken = |rank: usize| outline.as_ref().filter(|_| rank < crate::setup::rank(&order, last.as_deref()));
    let mut standing: Vec<_> = found.iter().map(|b| (b.corners, taken(b.rank))).collect();
    if takes && found.iter().all(|b| b.clipped) {
        let Some(stock) = setup_stock::effective_stock_aabb(world, setup) else { return Ok(None) };
        standing.push((corners_of(&stock), None));
    }
    let Ok(carried) = super::carried_stock::judged(world, op_name, setup, tool.diameter * 0.5) else { return Ok(None) };
    let Ok(copies) = super::blocks_beside::by_place(world, op_name, setup, carried.stock.as_ref()) else { return Ok(None) };
    standing.extend(copies.iter().filter_map(|points| box_round(points)).map(|corners| (corners, None)));
    for (corners, taken) in &standing {
        cancel::check_inner()?;
        if parts.hit(corners, *taken) {
            return Ok(Some(false));
        }
    }
    Ok(Some(true))
}

/// The height, at the end of the search, from which the spindle is not stated: its nose
/// with no stated body, and the top of the nose where the machine states only that.
/// `None`: the whole body is stated, or there is no milling spindle.
fn unstated_from(machine: Option<&Machine>, nose: f64) -> Option<f64> {
    gap_of(machine).map(|gap| match gap {
        HousingGap::Body => nose,
        HousingGap::Head => nose + housing_of(machine).map_or(0.0, |(_, length)| length),
    })
}

/// The setup whose own stock the user declared last, from `into` back over the setups
/// that take their stock and the copies that nobody edited. In its hold no block of a
/// setup before it stands over its outline.
fn declared(world: &World, into: &str) -> Option<String> {
    let own = |at: &str| setup_stock::effective(world, at) != Some(StockSource::FromPrevious) && setup_stock::has_declared_stock(world, Some(at));
    std::iter::successors(Some(into.to_owned()), |at| setup_stock::previous(world, at)).find(|at| own(at))
}

/// The own stock of `at` as it stands in `into`; `None` when it is not upright there, so that its outline proves nothing.
fn facets(world: &World, at: &str, into: &str) -> Option<Vec<Triangle>> {
    let t = crate::setup_relative::transform_between(world, at, into).ok()?;
    let moved = |p: Point3| transform_point(p, t.pos, t.rot);
    if moved(Point3::new(0.0, 0.0, 1.0)).z - moved(Point3::new(0.0, 0.0, 0.0)).z < 1.0 - 1e-9 {
        return None;
    }
    let mesh = crate::model::world_facets(world, &crate::setup::stock_entity(world, Some(at))?)?;
    Some(mesh.iter().map(|f| Triangle::new(moved(f.a), moved(f.b), moved(f.c))).collect())
}

/// The box round these points; `None` for no point.
fn box_round(points: &[Point3]) -> Option<[Point3; 8]> {
    let around = |pick: fn(f64, f64) -> f64| points.iter().copied().reduce(|a, b| Point3::new(pick(a.x, b.x), pick(a.y, b.y), pick(a.z, b.z)));
    Some(corners_of(&Aabb { min: around(f64::min)?, max: around(f64::max)? }))
}

#[cfg(test)]
#[path = "probe_way_down_tests.rs"]
mod tests;
