//! What a cut of a DXF drawing asks the person, for a program that was made before it asked (#10159).
//!
//! The stamp of such a program has moved (`dxf_outline::stamp_salt`), so it reads Stale. "The inputs
//! changed" is no help there: the person changed nothing, and a new generation asks. So the Stale
//! reason and the post give the text of that question.
//!
//! Provenance: our own words over our own refusals; no vendor material.

use flecs_ecs::prelude::{Entity, World};

use crate::schema::Operation;

use super::dxf_outline::has_unsure_side;
use super::{OpParams, chamfer_sketch, contour_sketch, laser_sketch, plasma_sketch};

/// The refusal that a new generation of `op` gives, when the operation reads an Auto side that is not
/// sure; `None` for each other operation.
pub(super) fn of(world: &World, op: &Operation) -> Option<String> {
    let (src, params) = (&op.src, &op.params);
    if !has_unsure_side(world, src, params) {
        return None;
    }
    let why = match params {
        OpParams::Contour { .. } => contour_sketch::account(world, src, params).1,
        OpParams::Chamfer2D { .. } => chamfer_sketch::account(world, src, params).1,
        OpParams::PlasmaProfile(_) => plasma_sketch::account(world, src, params).1,
        OpParams::LaserProfile(_) => laser_sketch::account(world, src).1,
        _ => None,
    }?;
    // Two of the four put the head of the error before their text.
    Some(why.trim_start_matches("invalid machining parameters: ").to_owned())
}

/// The same for the operation `entity`, as the end of a line of the post; empty without a question.
pub(crate) fn after_stale(world: &World, entity: &Entity) -> String {
    crate::model::operation_of(world, entity).and_then(|op| of(world, &op)).map(|why| format!(": {why}")).unwrap_or_default()
}
