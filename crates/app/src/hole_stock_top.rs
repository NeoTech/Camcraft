//! #10320: holes that took their height from the stock top follow it. A
//! hole pattern with no typed top marks its operations with the hole depth
//! (`OperationMeta::stock_top_depth`). `SetStock` then moves each hole of
//! such an operation that still has its entry on the old top of the stock
//! and that depth, in the same undo step. A hole that something else moved
//! off either stays, as the work zero of #8281 does.
//!
//! Provenance: our own design notes over our own stock and hole model; no
//! vendor material.

use flecs_ecs::prelude::World;

use crate::commands::Command;
use crate::geometry::Aabb;
use crate::model;
use crate::drilling::CycleChoice;
use crate::operation::{Height, OpParams};
use crate::schema::{Operation, OperationMeta};
use crate::wcs_stock_anchor::SAME_MM;

/// Marks operation `name`, just created in the same undo group: its holes
/// are `depth` deep from the top of the stock.
pub(crate) struct MarkStockTop {
    pub name: String,
    pub depth: f64,
}

impl MarkStockTop {
    fn write(&self, world: &World, depth: Option<f64>) {
        if let Some(e) = model::find_by_name(world, &self.name) {
            let meta = model::operation_meta_of(world, &e);
            e.entity_view(world).set(OperationMeta { stock_top_depth: depth, ..meta });
        }
    }
}

impl Command for MarkStockTop {
    fn apply(&self, world: &World) {
        self.write(world, Some(self.depth));
    }

    fn invert(&self, world: &World) {
        self.write(world, None);
    }
}

/// The holes that one stock change moves: (operation, parameters before,
/// parameters after). The stamp and the path stay, so the operation reads
/// Stale.
#[derive(Default)]
pub(crate) struct HoleFollow(Vec<(String, OpParams, OpParams)>);

impl HoleFollow {
    /// The moves when the stock entity `stock` gets the box `new`. Only a
    /// setup that reads its own block counts (`reads_own_stock`).
    pub(crate) fn of(world: &World, stock: &str, new: Option<Aabb>) -> Self {
        let (Some(old), Some(new)) = (model::stock_world_aabb_named(world, stock), new) else {
            return Self::default();
        };
        let (from, to) = (old.max.z, new.max.z);
        let moved = crate::setup::operation_order(world).into_iter().filter_map(|(name, e)| {
            let depth = model::operation_meta_of(world, &e).stock_top_depth?;
            let op = model::stored_operation_of(world, &e)?;
            let setup = crate::setup::effective(world, op.setup.as_deref());
            if crate::setup::stock_entity_name(world, setup.as_deref()) != stock
                || !crate::wcs_stock_anchor::reads_own_stock(world, setup.as_deref())
            {
                return None;
            }
            let next = lifted(&op.params, depth, from, to)?;
            Some((name, op.params, next))
        });
        Self(moved.collect())
    }

    pub(crate) fn apply(&self, world: &World) {
        for (name, _, next) in &self.0 {
            write(world, name, next);
        }
    }

    pub(crate) fn invert(&self, world: &World) {
        for (name, prev, _) in &self.0 {
            write(world, name, prev);
        }
    }
}

fn write(world: &World, name: &str, params: &OpParams) {
    let Some(e) = model::find_by_name(world, name) else { return };
    if let Some(op) = model::stored_operation_of(world, &e) {
        e.entity_view(world).set(Operation { params: params.clone(), ..op });
    }
}

/// `params` with each hole that is `depth` deep from `from` moved to `to`,
/// and the bottom of a spot drill with it; `None` when no hole is.
fn lifted(params: &OpParams, depth: f64, from: f64, to: f64) -> Option<OpParams> {
    let same = |a: f64, b: f64| (a - b).abs() <= SAME_MM;
    let mut next = params.clone();
    let (OpParams::Drill { holes, .. } | OpParams::Bore { holes, .. } | OpParams::Thread { holes, .. }) = &mut next else {
        return None;
    };
    let mut any = false;
    for h in holes.iter_mut().filter(|h| same(h.entry_z, from) && same(h.entry_z - h.floor_z, depth)) {
        h.entry_z = to;
        h.floor_z = to - depth;
        any = true;
    }
    if let OpParams::Drill { cycle: CycleChoice::Spot, bottom_z, .. } = &mut next
        && *bottom_z == Some(Height::fixed(from - depth))
    {
        *bottom_z = Some(Height::fixed(to - depth));
    }
    any.then_some(next)
}
