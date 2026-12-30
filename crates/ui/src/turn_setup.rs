//! Axial references of one fitted turning setup, in world millimetres.
//! Provenance: the stock mesh, chuck placement and drawn-body laws in
//! camcraft_app (commands::accessory, accessory::chuck, accessory::mesh).
//! These are display dimensions. They say nothing about tool clearance.

use camcraft_app::accessory::{Accessory, chuck};
use camcraft_app::geometry::{Point3, Triangle};
use camcraft_app::schema::Location;
use camcraft_app::stock::{StockShape, stock_mesh};
use camcraft_app::{fixture, model, setup, setup_stock};
use flecs_ecs::prelude::World;

mod cache;
pub(crate) use cache::Cache;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct TurnSetup {
    pub(crate) center_xy: [f64; 2],
    pub(crate) stock_od: f64,
    pub(crate) stock_bottom_z: f64,
    pub(crate) stock_front_z: f64,
    pub(crate) chuck_face_z: f64,
    pub(crate) jaw_front_z: f64,
    /// Length of bar projecting beyond the front of the jaws.
    pub(crate) projection: f64,
    pub(crate) jaws: u8,
}

// Mesh identity tolerance in accessory::mesh::is_drawn_as, not a shop tolerance.
const SAME_MM: f64 = 1e-6;

fn same(a: Point3, b: Point3) -> bool {
    (a.x - b.x).abs() <= SAME_MM && (a.y - b.y).abs() <= SAME_MM && (a.z - b.z).abs() <= SAME_MM
}

fn upright(at: Location) -> bool {
    // A yaw about the spindle is immaterial. Never treat a tilt or a
    // reversed end as an upright setup just because its box is square.
    let [x, y, z, w] = at.rot;
    at.pos.is_finite() && x == 0.0 && y == 0.0 && (z * z + w * w - 1.0).abs() <= 1e-12
}

fn original_stock(shape: &StockShape, drawn: &[Triangle]) -> bool {
    let Some(made) = stock_mesh(shape) else { return false };
    made.len() == drawn.len() && drawn.iter().zip(made).all(|(a, b)| same(a.a, b.a) && same(a.b, b.b) && same(a.c, b.c))
}

/// For a cache miss only. Inspect the actual setup, not the projected screen
/// or the current cut. The document stores the resulting fit, not how the
/// operator arrived at it, so recheck the seat and grip against today's bar.
pub(crate) fn inspect(world: &World) -> Option<TurnSetup> {
    let active = setup::active(world);
    let here = active.as_deref();
    if setup_stock::uses_carried_stock(world, here) || !setup_stock::has_declared_stock(world, here) {
        return None;
    }
    let stock = setup::stock_entity(world, here)?;
    let shape = model::stock_def_of(world, &stock)?;
    let StockShape::Cylinder { diameter, height } = shape else { return None };
    let blank = model::transform_of(world, &stock)?;
    let blank_mesh = model::facets_of(world, &stock)?;
    if !upright(blank) || !shape.is_bounded() || !original_stock(&shape, &blank_mesh) {
        return None;
    }

    let mut candidates = fixture::tagged(world, here).into_iter().filter_map(|(_, e)| {
        let def = fixture::def_of(world, &e)?;
        let a = def.accessory?;
        chuck::is_chuck(&a).then_some((e, a, def.fixed))
    });
    let (entity, accessory, fixed) = candidates.next()?;
    if fixed || candidates.next().is_some() {
        return None;
    }
    let (jaws, jaw) = match &accessory {
        Accessory::ThreeJawChuck(jaw) => (3, jaw),
        Accessory::FourJawChuck(jaw) => (4, jaw),
        _ => return None,
    };
    let mount = model::transform_of(world, &entity)?;
    let drawn = model::facets_of(world, &entity)?;
    if !upright(mount) || !accessory.is_drawn_as(&drawn) {
        return None;
    }
    let bounds = model::stock_world_aabb_for(world, here)?;
    let (fitted, seat) = chuck::fit_to_stock(&accessory, &bounds).ok()?;
    // For a jaw chuck the fit changes only the closing diameter and pose.
    // Use the same box as InsertAccessory, including the flats of a yawed bar.
    let closure = match fitted {
        Accessory::ThreeJawChuck(c) | Accessory::FourJawChuck(c) => c.grip_diameter,
        _ => return None,
    };
    if !same(mount.pos, seat) || (closure - jaw.grip_diameter).abs() > SAME_MM {
        return None;
    }
    let stock_front_z = blank.pos.z + height;
    let jaw_front_z = mount.pos.z + jaw.jaw_height;
    let projection = stock_front_z - jaw_front_z;
    if !projection.is_finite() || projection <= 0.0 || jaw_front_z <= blank.pos.z {
        return None;
    }
    Some(TurnSetup {
        center_xy: [blank.pos.x, blank.pos.y],
        stock_od: diameter,
        stock_bottom_z: blank.pos.z,
        stock_front_z,
        chuck_face_z: mount.pos.z,
        jaw_front_z,
        projection,
        jaws,
    })
}

#[cfg(test)]
mod tests;
