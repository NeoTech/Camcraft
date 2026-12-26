//! A block that a setup in the middle of a carry declares (#9140).
//!
//! Setup2 takes the stock of Setup1 and declares a larger block. Setup2 is
//! judged against that block (#9073, #9139). Setup3 takes what Setup2 leaves,
//! and the carry starts at the stock of Setup1: it reads the turns and the
//! cuts, and not the block of Setup2. So Setup3 is judged as if that material
//! is not there.
//!
//! ## The laws here
//!
//! - **The post is held by name.** One of the two readings is wrong, and the
//!   document does not say which one. The user corrects the stock.
//! - **Each setup between is read**, with or without an operation. The route
//!   of the simulation can leave a setup out, so the setups are walked here by
//!   their stock source.
//! - **Each side is compared**, not only the top: a side or the bottom in the
//!   setup between can be the top in a setup that is turned.
//! - **A model is also read from +Z** in the frame of the setup that takes it:
//!   it can leave a part of its bounds empty, over its top, under it or between
//!   two of its layers (#9199).
//! - **A setup that declares the whole block itself is not held.** It is judged
//!   against its own declared stock, so the material is not lost. A block that
//!   goes under the bounds of the carried stock is still held. That judgement
//!   reads material there now (#9199), and this hold stays as the stricter one.
//! - **The document is read, not a cached path.** A block that is made larger
//!   after the path was made holds the post too, and no stamp is necessary.
//!
//! Provenance: our own design; plain re-clamp practice, no vendor material
//! consulted.

use flecs_ecs::prelude::World;

use crate::geometry::{Point3, Triangle, transform_point};
use crate::model;
use crate::setup;
use crate::setup_align;
use crate::setup_relative::transform_between;
use crate::setup_stock::{self, StockSource};
use crate::setup_stock_copy::{missing, program_setups};
use crate::stock::StockShape;

/// The slack of two bottoms, mm: over the noise of a turned block.
const BOTTOM_TOL: f64 = 1e-5;

/// One line for each setup that declares more than it takes, where a later
/// setup of the program takes its stock through it.
#[must_use]
pub(crate) fn program_problems(world: &World) -> Vec<String> {
    let mut named: Vec<String> = Vec::new();
    let mut out = Vec::new();
    for (user, _) in program_setups(world) {
        let Some((origin, between)) = way_back(world, &user) else { continue };
        for mid in between {
            if named.contains(&mid)
                || !setup_stock::has_declared_stock(world, Some(&mid))
                || declares_all_of(world, &origin, &mid, &user)
            {
                continue;
            }
            let what = match past(world, &origin, &mid, &user) {
                Ok(None) => continue,
                Ok(Some(what)) => format!("declares a stock that {what}"),
                Err(why) => format!("declares a stock that cannot be compared with it ({why})"),
            };
            out.push(format!(
                "setup '{user}' takes the stock of setup '{origin}' through setup '{mid}', and setup '{mid}' {what} - \
                 that material is not carried into '{user}', so a move there can go into material that no check sees: \
                 set the stock of '{mid}' to the stock that it takes, or set the stock of '{origin}' to the full block"
            ));
            named.push(mid);
        }
    }
    out
}

/// The setup whose stock is carried into `user`, and the setups between the
/// two, the nearest one first. `None` when `user` starts from its own stock.
fn way_back(world: &World, user: &str) -> Option<(String, Vec<String>)> {
    let takes = |s: &str| setup_stock::effective(world, s) == Some(StockSource::FromPrevious);
    if !takes(user) {
        return None;
    }
    let mut at = setup_stock::previous(world, user)?;
    let mut between = Vec::new();
    // Each step goes one setup back, so the first setup ends the walk.
    while takes(&at) {
        let Some(before) = setup_stock::previous(world, &at) else { break };
        between.push(std::mem::replace(&mut at, before));
    }
    Some((at, between))
}

/// Does `user` declare a stock that holds the whole block of `mid`? It is then
/// judged against that stock (#9073, #9139, #9199), and no material is lost. A
/// block of `mid` that goes under the bounds of the carried stock reads `false`
/// all the same, the stricter answer. Two stocks that cannot be
/// compared read `false` too: the post stays held.
fn declares_all_of(world: &World, origin: &str, mid: &str, user: &str) -> bool {
    setup_stock::has_declared_stock(world, Some(user))
        && matches!(past(world, user, mid, user), Ok(None))
        && matches!(goes_under(world, origin, mid, user), Ok(false))
}

/// Does the block of `mid` go under the bottom of the stock of `origin`, seen
/// in `user`?
fn goes_under(world: &World, origin: &str, mid: &str, user: &str) -> Result<bool, String> {
    let bottom = |s: &str| -> Result<f64, String> {
        let none = || format!("the stock of '{s}' has no geometry");
        let e = setup::stock_entity(world, Some(s)).ok_or_else(none)?;
        let facets = seen(world, &model::world_facets(world, &e).ok_or_else(none)?, s, user)?;
        setup_align::bounds(facets.iter().flat_map(|f| [f.a, f.b, f.c])).map(|b| b.min.z).ok_or_else(none)
    };
    let (declared, carried) = (bottom(mid)?, bottom(origin)?);
    if !(declared.is_finite() && carried.is_finite()) {
        return Err("the bottom of a stock is not a finite number".into());
    }
    Ok(declared < carried - BOTTOM_TOL)
}

/// `facets` of the setup `from`, in the frame of the setup `to`.
fn seen(world: &World, facets: &[Triangle], from: &str, to: &str) -> Result<Vec<Triangle>, String> {
    let t = transform_between(world, from, to)?;
    let p = |q: Point3| transform_point(q, t.pos, t.rot);
    Ok(facets.iter().map(|f| Triangle::new(p(f.a), p(f.b), p(f.c))).collect())
}

/// Where the block of `mid` stands outside the stock of `origin`, in words. A
/// model is also read from +Z of `user`.
fn past(world: &World, origin: &str, mid: &str, user: &str) -> Result<Option<String>, String> {
    let stock = |s: &str| {
        let e = setup::stock_entity(world, Some(s))?;
        Some((model::stock_def_of(world, &e)?, model::transform_of(world, &e).unwrap_or_default(), model::world_facets(world, &e)?))
    };
    let of = |s: &str| stock(s).ok_or_else(|| format!("the stock of '{s}' has no geometry"));
    let (shape, at, carried) = of(origin)?;
    let (_, _, declared) = of(mid)?;
    let points = |facets: &[Triangle]| -> Vec<Point3> { facets.iter().flat_map(|f| [f.a, f.b, f.c]).collect() };
    let bounds = setup_align::bounds(points(&carried).into_iter()).map(|b| (b.min, b.max));
    let sides = missing(&points(&seen(world, &declared, mid, origin)?), &shape, at, bounds)?;
    if !sides.is_empty() {
        return Ok(Some(format!("stands past it by {}, seen in '{origin}'", sides.join(", "))));
    }
    if matches!(shape, StockShape::FromModel { .. })
        && crate::rest::stands_past(&seen(world, &declared, mid, user)?, &seen(world, &carried, origin, user)?)?
    {
        return Ok(Some(format!("has material where it has none, seen in '{user}'")));
    }
    Ok(None)
}
