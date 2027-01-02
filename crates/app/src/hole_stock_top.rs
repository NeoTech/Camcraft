//! #10320: holes that took their height from the stock top follow it. A
//! hole pattern with no typed top marks its operations with a
//! [`StockTopLink`] (`OperationMeta::stock_top`). `SetStock` then moves each
//! hole of such an operation that still has its entry on the old top of the
//! stock and its floor where the link puts it, in the same undo step. A hole
//! that something else moved off either stays, as the work zero of #8281
//! does. A through hole that reached the stock bottom keeps reaching it.
//!
//! Provenance: our own design notes over our own stock and hole model; no
//! vendor material.

use flecs_ecs::prelude::World;
use serde::{Deserialize, Serialize};

use crate::commands::Command;
use crate::geometry::Aabb;
use crate::model;
use crate::drilling::CycleChoice;
use crate::operation::{Height, OpParams};
use crate::schema::{Operation, OperationMeta};
use crate::wcs_stock_anchor::SAME_MM;

/// How the holes of one operation hang on the stock.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct StockTopLink {
    /// The depth of the holes from the stock top (mm).
    pub depth: f64,
    /// How far the floor stood below the stock bottom (mm, 0 on it), read by
    /// through holes only. `None`: the holes stopped short of the bottom.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub past_bottom: Option<f64>,
}

impl StockTopLink {
    /// The link of holes `depth` deep from the top of the block `stock`.
    pub(crate) fn new(stock: &Aabb, depth: f64) -> Self {
        let past = stock.min.z - (stock.max.z - depth);
        Self { depth, past_bottom: (past >= -SAME_MM).then_some(past) }
    }

    /// The floor of a linked hole in the block `stock`.
    fn floor(&self, stock: &Aabb, through: bool) -> f64 {
        match self.past_bottom {
            Some(past) if through => stock.min.z - past,
            _ => stock.max.z - self.depth,
        }
    }
}

/// Marks operation `name`, just created in the same undo group.
pub(crate) struct MarkStockTop {
    pub name: String,
    pub link: StockTopLink,
}

impl MarkStockTop {
    fn write(&self, world: &World, link: Option<StockTopLink>) {
        if let Some(e) = model::find_by_name(world, &self.name) {
            let meta = model::operation_meta_of(world, &e);
            e.entity_view(world).set(OperationMeta { stock_top: link, ..meta });
        }
    }
}

impl Command for MarkStockTop {
    fn apply(&self, world: &World) {
        self.write(world, Some(self.link));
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
        let moved = crate::setup::operation_order(world).into_iter().filter_map(|(name, e)| {
            let meta = model::operation_meta_of(world, &e);
            // Places given before a turn wait for a new pick: leave them.
            let link = meta.stock_top.filter(|_| !crate::commands::turn_places::held(&meta.needs_review))?;
            let op = model::stored_operation_of(world, &e)?;
            let setup = crate::setup::effective(world, op.setup.as_deref());
            if crate::setup::stock_entity_name(world, setup.as_deref()) != stock
                || !crate::wcs_stock_anchor::reads_own_stock(world, setup.as_deref())
            {
                return None;
            }
            let next = lifted(&op.params, link, &old, &new)?;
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

/// `params` with each linked hole of the block `old` moved to the block
/// `new`, and the bottom of a spot drill with it; `None` when no hole is.
fn lifted(params: &OpParams, link: StockTopLink, old: &Aabb, new: &Aabb) -> Option<OpParams> {
    let same = |a: f64, b: f64| (a - b).abs() <= SAME_MM;
    let mut next = params.clone();
    let (OpParams::Drill { holes, .. } | OpParams::Bore { holes, .. } | OpParams::Thread { holes, .. }) = &mut next else {
        return None;
    };
    let mut any = false;
    for h in holes.iter_mut() {
        if same(h.entry_z, old.max.z) && same(h.floor_z, link.floor(old, h.through)) {
            h.entry_z = new.max.z;
            h.floor_z = link.floor(new, h.through);
            any = true;
        }
    }
    if let OpParams::Drill { cycle: CycleChoice::Spot, bottom_z, .. } = &mut next
        && *bottom_z == Some(Height::fixed(old.max.z - link.depth))
    {
        *bottom_z = Some(Height::fixed(new.max.z - link.depth));
    }
    any.then_some(next)
}
