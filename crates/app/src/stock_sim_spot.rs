//! The post stock verdict credits only cells cut inside one authored SpotTo cone.
//! Provenance: elementary cone geometry and the program's own planned moves.

use flecs_ecs::prelude::World;
use crate::cl::MoveKind;
use crate::geometry::Point3;
use crate::stock_sim::{Deviation, Dexel, Planned};

pub(super) fn credit(world: &World, planned: &[Planned], dev: &mut Deviation, dex: &Dexel) {
    if dev.gouge_cells == 0 || (dev.cells_x, dev.cells_y, dev.cell) != (dex.nx, dex.ny, dex.cell) || dev.dev.len() != dex.nx * dex.ny { return; }
    let mut cones = Vec::new();
    for p in planned {
        let Some(e) = crate::model::find_by_name(world, &p.name) else { continue; };
        let Some(op) = crate::model::operation_of(world, &e) else { continue; };
        let Some(tool_e) = crate::model::find_by_name(world, &op.tool) else { continue; };
        let Some(tool) = crate::model::tool_of(world, &tool_e) else { continue; };
        let cs = crate::operation::material_source::spot_cones_of(&op.params, &tool);
        if cs.is_empty() { continue; }
        for c in cs {
            if p.moves.iter().any(|m| m.kind != MoveKind::Rapid && m.arc.is_none() && (m.from.x-c.xy.x).abs() <= 1e-6 && (m.to.x-c.xy.x).abs() <= 1e-6 && (m.from.y-c.xy.y).abs() <= 1e-6 && (m.to.y-c.xy.y).abs() <= 1e-6 && (m.to.z-c.tip_z).abs() <= 1e-6) {
                cones.push((p.name.as_str(), c));
            }
        }
    }
    if cones.is_empty() { return; }
    let mut changed = false;
    for (k, v) in dev.dev.iter_mut().enumerate() {
        if !v.is_finite() || *v >= -dev.tol { continue; }
        let xy = dex.center(k % dex.nx, k / dex.nx);
        let cut = dex.top_at(k);
        let part = cut - *v;
        if let Some((name, _)) = cones.iter().find(|(_, c)| c.contains_cut(xy.x, xy.y, part, cut)) {
            // An ordinary op could be the cause too: never clear its cells.
            let other = planned.iter().any(|p| p.name != *name && p.moves.iter().any(|m| {
                m.kind != MoveKind::Rapid && m.from.z.min(m.to.z) <= cut + dev.tol
                    && (m.from.x - xy.x).hypot(m.from.y - xy.y) <= p.radius + dev.cell
                    && (m.to.x - xy.x).hypot(m.to.y - xy.y) <= p.radius + dev.cell
            }));
            if !other { *v = f64::NAN; changed = true; }
        }
    }
    if changed {
        dev.gouge_cells = 0; dev.gouge_volume = 0.0; dev.max_gouge = 0.0; dev.max_gouge_at = None;
        for (k, &v) in dev.dev.iter().enumerate() {
            if v.is_finite() && v < -dev.tol {
                dev.gouge_cells += 1; dev.gouge_volume -= v * dex.cell * dex.cell;
                if -v > dev.max_gouge {
                    dev.max_gouge = -v;
                    let xy = dex.center(k % dex.nx, k / dex.nx);
                    dev.max_gouge_at = Some(Point3::new(xy.x, xy.y, dex.top_at(k)));
                }
            }
        }
    }
}
