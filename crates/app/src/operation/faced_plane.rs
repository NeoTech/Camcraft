//! The plane that the whole-top Faces of a setup leave, for the view: the stock
//! as it stands when an operation starts (flow v2 4.3). Display only: no
//! generator, stamp or post check reads it.
//! Provenance: our own design notes; the stock after a facing cut is general
//! machining knowledge.

use flecs_ecs::prelude::World;

use super::{resolve_height, OpParams, SrcRef};
use crate::model;

/// The lowest plane that the whole-stock Faces of `setup` leave (Cut Z plus the
/// floor allowance), over the operations that come before `before` (all of
/// them with `None`). `None` with no such Face. A suppressed Face, a Face with
/// a pick or an area control, a tilted Face, and a height that does not resolve
/// without a pick are not read: the raw stock stands for it.
#[must_use]
pub fn faced_plane(world: &World, setup: Option<&str>, before: Option<&str>) -> Option<f64> {
    let here = crate::setup::effective(world, setup);
    crate::setup::operation_order(world)
        .iter()
        .take_while(|(name, _)| before != Some(name.as_str()))
        .filter_map(|(_, e)| model::operation_of(world, e))
        .filter(|op| !op.suppressed && op.src == SrcRef::Stock && op.area == Default::default())
        .filter(|op| crate::setup::effective(world, op.setup.as_deref()) == here)
        .filter_map(|op| match &op.params {
            OpParams::Face { cut_z, floor_stock, tilt: None, .. } => {
                resolve_height(world, setup, None, *cut_z).map(|z| z + floor_stock).filter(|z| z.is_finite())
            }
            _ => None,
        })
        .reduce(f64::min)
}
