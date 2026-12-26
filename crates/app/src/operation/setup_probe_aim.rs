//! Where the probe of "Probe work offset" touches (#6645, #8755, #8770): the
//! stock that stands in its setup when the program gets there.
//! Provenance: our own design; split out of `job.rs` for the 400-line law.

use flecs_ecs::prelude::World;

use super::super::carried_stock::Incoming;
use super::{GenError, OpParams};
use crate::commands::setup_probe::OVER_STOCK;
use crate::geo2d::Point2;
use crate::stock_sim::{Columns, Dexel};

/// Whether the operation is the probe that a setup manages.
fn is_setup_probe(world: &World, op_name: &str) -> bool {
    !op_name.is_empty() && crate::model::find_by_name(world, op_name).is_some_and(|e| crate::model::operation_meta_of(world, &e).setup_work_offset_probe)
}

/// A rapid that is less than this over a stock can post at the height of the stock,
/// mm: a program in inches states 0.0001 in, so it is wrong by up to 0.00127 mm.
const TOUCHES: f64 = 2e-3;

/// `clearance` where it is over the stock beside the own block (#8908): the tool
/// goes down to it where the setup before it ended, then across. In that stock,
/// or on it, the margin of the probe over the stock. The user can have a reason for
/// less than that margin, for example the end of the Z stroke.
fn clear_of(clearance: f64, beside: Option<f64>) -> f64 {
    beside.filter(|top| clearance <= top + TOUCHES).map_or(clearance, |top| top + OVER_STOCK)
}

/// Give the setup probe its target, and a clearance over the stock: at least 25 over
/// the stock that it touches, and over all that stands beside it ([`clear_of`]).
/// Returns the highest top of the stock where cuts stand behind a clip: the
/// probe is judged on that stock, not on the uncut block of its setup.
/// `incoming` is the stock carried in, and whether its grid is not to be read.
pub(super) fn aim(world: &World, op_name: &str, setup: Option<&str>, (incoming, distrust_prior): (Option<&Incoming>, bool), tool_r: f64, params: &mut OpParams, clearance: &mut f64) -> Result<Option<f64>, GenError> {
    let OpParams::Probe { target, .. } = params else { return Ok(None) };
    if !is_setup_probe(world, op_name) {
        return Ok(None);
    }
    let refuse = |e: String| GenError::Invalid(format!("{op_name}: {e}"));
    if let Some(incoming) = incoming.filter(|_| distrust_prior) {
        return Err(refuse(format!(
            "setup-managed 'Probe work offset' cannot use declared stock beyond carried stock from '{}'",
            incoming.origin.as_deref().unwrap_or("prior setup")
        )));
    }
    let stands = crate::rest::standing_stock(world, op_name, setup).map_err(refuse)?;
    let standing = stands.grid.as_ref();
    let highest = |grid: &Dexel| {
        let cols = Columns::of_grid(grid);
        let tops = (0..cols.ny()).flat_map(|iy| (0..cols.nx()).map(move |ix| (ix, iy))).map(|(ix, iy)| cols.top_at(ix, iy));
        tops.filter(|z| z.is_finite()).fold(f64::NEG_INFINITY, f64::max)
    };
    // A column that is cut through keeps the depth of the cutter: a finite top
    // at or below the floor, where no material stands.
    let top_at = |grid: &Dexel, x: f64, y: f64, floor: f64| Columns::of_grid(grid).top_over(Point2::new(x, y)).filter(|z| z.is_finite() && *z > floor + 1e-6);
    if let Some(incoming) = incoming.filter(|_| standing.is_some() || crate::rest::cuts_ahead(world, op_name, setup)) {
        let judged = standing.map(highest);
        let body = match standing {
            Some(grid) => crate::rest::bounds_in(grid, incoming.block).map(|b| (b, std::borrow::Cow::Borrowed(grid))),
            None => crate::rest::carried_stock_body(world, op_name, setup, tool_r, incoming.block).map_err(refuse)?.map(|(b, grid)| (b, std::borrow::Cow::Owned(grid))),
        };
        let ((bmin, bmax), grid) = body.ok_or_else(|| refuse("setup-managed 'Probe work offset' has no verified incoming carried stock".to_owned()))?;
        let cx = 0.5 * (bmin.x + bmax.x);
        let cy = 0.5 * (bmin.y + bmax.y);
        let top_z = top_at(&grid, cx, cy, bmin.z)
            .ok_or_else(|| refuse(format!("incoming carried stock has no solid top surface at probe center ({cx:.2}, {cy:.2})")))?;
        *target = [cx, cy, top_z];
        let beside = stands.highest(world, setup, Some((&grid, incoming.origin.as_deref()))).map_err(refuse)?;
        *clearance = clear_of(clearance.max(top_z + OVER_STOCK), beside);
        return Ok(judged);
    }
    let (mut at, stock_top) = crate::commands::setup_probe::stock_surface_target(world, setup).map_err(refuse)?;
    let mut judged = None;
    if let Some(grid) = standing {
        // The face of the block is exact; the grid says only what was cut off.
        let floor = crate::setup_stock::effective_stock_aabb(world, setup).map(|b| b.min.z).ok_or_else(|| refuse("the setup has no stock".to_owned()))?;
        let top = top_at(grid, at[0], at[1], floor)
            .ok_or_else(|| refuse(format!("no stock stands at the probe center ({:.2}, {:.2}) after the cuts before this setup", at[0], at[1])))?;
        at[2] = at[2].min(top);
        judged = Some(highest(grid).min(stock_top));
    }
    *target = at;
    let beside = stands.highest(world, setup, standing.map(|grid| (grid, None))).map_err(refuse)?;
    *clearance = clear_of(clearance.max(stock_top + OVER_STOCK), beside);
    Ok(judged)
}
