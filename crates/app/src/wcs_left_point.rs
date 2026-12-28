//! The point of the stock of an earlier setup that a work zero was set on. Such a zero
//! is a fixed one (#8438): it does not move when the earlier cuts change. This keeps
//! which of the 27 points of the box it was, so that the window can say when that point
//! is somewhere else now. Nothing reads it to place a zero, to generate or to post.
//! Provenance: our own rule over our own stock model; no vendor material.

use flecs_ecs::prelude::*;

use crate::geometry::Point3;
use crate::setup_stock::{self, StockSource};
use crate::stock_corner::Read;
use crate::wcs_stock_anchor::point;

/// The low (0), centre (1) or high (2) index on each axis of the box round the stock
/// that the setup took over when the zero was set. Rides the `Wcs` entity; absent for
/// every other zero and in every older file.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct WcsLeftPoint(pub [u8; 3]);

#[must_use]
pub fn of_entity(world: &World, entity: &Entity) -> Option<WcsLeftPoint> {
    entity.entity_view(world).try_get::<&WcsLeftPoint>(|p| *p)
}

/// Write it on a WCS entity; `None` removes it.
pub fn set(world: &World, entity: &Entity, at: Option<WcsLeftPoint>) {
    let view = entity.entity_view(world);
    match at {
        Some(p) => {
            view.set(p);
        }
        None => {
            view.remove(world.component::<WcsLeftPoint>());
        }
    }
}

/// The words that each line of [`moved`] has.
pub const CHECK: &str = "check the work zero";

/// The line for a zero of `name` whose point of the stock is not where the zero is any
/// more. `found` is the setup's corner read. `None` for a setup on its own stock, for a
/// zero that was not set on such a point, and while nobody knows what is left.
#[must_use]
pub fn moved(world: &World, name: &str, found: &Read) -> Option<String> {
    if setup_stock::effective(world, name) != Some(StockSource::FromPrevious) {
        return None;
    }
    let prev = setup_stock::previous(world, name)?;
    let Read::Box(b) = found else { return None };
    let wcs = crate::setup::wcs_entity(world, Some(name))?;
    let WcsLeftPoint(cell) = of_entity(world, &wcs)?;
    let at = crate::model::transform_of(world, &wcs)?.pos;
    let now = point(b, cell);
    let off = [now[0] - at.x, now[1] - at.y, now[2] - at.z];
    if !off.iter().all(|v| v.is_finite()) || off.iter().all(|v| v.abs() <= 1e-3) {
        return None;
    }
    // The sides of a cut body can be known to one cell of the grid only.
    let near = crate::held_stock::rough(world, Some(name)).ok().flatten().map_or(1e-3, |h| h.tol.max(1e-3));
    let words = [("to the left", "to the right"), ("to the front", "to the back"), ("lower", "higher")];
    let by: Vec<String> = off
        .iter()
        .zip(words)
        .filter(|(v, _)| v.abs() > near)
        .map(|(v, (less, more))| format!("{:.2} mm {}", v.abs(), if *v < 0.0 { less } else { more }))
        .collect();
    if by.is_empty() {
        return None;
    }
    let mm = |v: f64| format!("{v:.2} mm");
    let place = crate::setup_origin::words_on(Point3::new(now[0], now[1], now[2]), b, "stock", &mm);
    Some(format!("{name}: {CHECK}. It was set on the {place}, that {prev} leaves. That point is {} now", by.join(", ")))
}
