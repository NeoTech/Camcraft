//! Two fixtures with known sizes that stand in each other (#10176, `seat_check`): a mod vise jaw
//! in a vise, a vise in a plate, two clamps in one place. No machine has it so. The operator moves
//! one of the two, and then the program and each fixture check read it where it does not stand.
//!
//! - **No stock is read.** Steel in steel is wrong with each stock, and with none. So it is asked
//!   after the seat of each setup, as the bed and the jaws are (`bed`, `in_a_jaw`).
//! - **A touch asks nothing**: a share of up to [`TOL`](crate::held_stock::TOL). A jaw that stands
//!   on its plate and a vise on a plate touch.
//! - **The sizes, not the mesh** (`solids`). A fixture that has none, or that has an imported shape
//!   over them, is not read: its sizes say nothing of that shape.
//! - **One owner for each question** ([`others_ask`]): a block and parallels in a vise are asked by
//!   `bed`, `housing` and `in_a_jaw`, and steel of the table in a mod vise jaw is #9966 and #9984.
//! - **A soft jaw can take the place of the hard plate of its vise** ([`for_a_plate`]), and the vise is
//!   drawn with that plate. Up to its thickness this is a warning, and deeper or in the bed a hold.
//! - **No seat is offered**: only the user knows which of the two stands wrong. A move of the one by
//!   the depth takes it out.
//!
//! Provenance: our own rule over `solids`.

use std::cell::OnceCell;

use flecs_ecs::prelude::{Entity, World};

use super::{Finding, Level, finding};
use crate::accessory::Accessory;
use crate::accessory::chuck::is_chuck;
use crate::accessory::mesh::same_facets;
use crate::geometry::{Point3, quat_rotate_point};
use crate::schema::{FixtureDef, Location};
use crate::{fixture, model};

#[path = "seat_check_solids.rs"]
mod solids;
use solids::Body;

/// The stable name of the finding.
pub(crate) const IN_EACH_OTHER: &str = "fixture_in_a_fixture";

/// A fixture with known sizes.
struct Sized {
    name: String,
    e: Entity,
    def: FixtureDef,
    at: Location,
    body: Body,
    /// The answer of [`as_drawn`]. It makes a mesh, so only two that meet by their sizes ask it.
    drawn: OnceCell<bool>,
}

/// Name each two fixtures of setup `declared`, whose stock is from `from`, that stand in each other.
pub(super) fn judge(world: &World, declared: Option<&str>, from: &str, out: &mut Vec<Finding>) {
    let setup = declared.unwrap_or_default();
    let mut all: Vec<Sized> = fixture::tagged(world, declared)
        .into_iter()
        .filter_map(|(name, e)| {
            let def = fixture::def_of(world, &e)?;
            let at = model::transform_of(world, &e).unwrap_or_default();
            let body = Body::of(&def, at)?;
            Some(Sized { name, e, def, at, body, drawn: OnceCell::new() })
        })
        .collect();
    // The finding is on what carries the other: a vise card then has it.
    all.sort_by_key(|s| rank(&s.def));
    for (i, a) in all.iter().enumerate() {
        for b in &all[i + 1..] {
            if others_ask(a, b, setup, out) {
                continue;
            }
            let Some(deep) = b.body.depth_in(&a.body) else { continue };
            if [a, b].iter().any(|s| !*s.drawn.get_or_init(|| as_drawn(world, &s.e, &s.def))) {
                continue;
            }
            let (level, what) = match for_a_plate(a, b) {
                Some(plate) => (
                    Level::Unchecked,
                    format!(
                        "the soft jaw '{}' is drawn {deep:.3} mm in a jaw of it. That is right only where it takes the place of the hard plate, which is {plate:.3} mm thick. With the plate on, it stands nearer to the cut: move it until it touches that jaw",
                        b.name
                    ),
                ),
                None => (
                    Level::Hold,
                    format!("{} {deep:.3} mm in it. No machine has two fixtures in one place: move one of them until they only touch, or correct its sizes", standing(b)),
                ),
            };
            out.push(finding(&a.name, setup, from, level, IN_EACH_OTHER, what));
        }
    }
}

/// Is the mesh of `e` the one that its sizes make? An import over a fixture leaves its sizes.
fn as_drawn(world: &World, e: &Entity, def: &FixtureDef) -> bool {
    let made = if let Some(p) = &def.vise {
        p.mesh()
    } else if let Some(j) = &def.mod_jaw {
        j.mesh()
    } else if let Some(a) = &def.accessory {
        a.mesh()
    } else if let Some(p) = def.plate.plate.as_ref().and_then(|p| p.params.as_ref()) {
        p.mesh()
    } else {
        return false;
    };
    made.ok().zip(model::facets_of(world, e)).is_some_and(|(made, now)| same_facets(&made, &now))
}

/// The thickness of the hard plate of the vise `a`, where the soft jaw `b` can stand in its place: it
/// stands upright with its back to one of the jaws, and in no steel but that plate. With no nest its
/// face and its back are the same steel, so the way that it is turned says nothing.
fn for_a_plate(a: &Sized, b: &Sized) -> Option<f64> {
    let p = a.def.vise.as_ref()?;
    let Some(Accessory::SoftJaw { spec, .. }) = &b.def.accessory else { return None };
    let along = |axis: Point3| {
        let (u, v) = (quat_rotate_point(a.at.rot, axis), quat_rotate_point(b.at.rot, axis));
        u.x * v.x + u.y * v.y + u.z * v.z
    };
    let (up, back) = (along(Point3::new(0.0, 0.0, 1.0)), along(Point3::new(0.0, 1.0, 0.0)));
    let square = up > 1.0 - 1e-9 && back.abs() > 1.0 - 1e-9;
    let in_the_plate = |plus: bool| b.body.depth_in(&Body::with_a_bare_jaw(p, a.at, plus)).is_none();
    let fits = in_the_plate(back > 0.0) || (spec.nest.is_none() && in_the_plate(back < 0.0));
    (square && fits).then_some(p.jaw_thickness)
}

/// A block, or a pair of them.
fn is_block(def: &FixtureDef) -> bool {
    matches!(def.accessory, Some(Accessory::Block { .. } | Accessory::Parallels { .. }))
}

/// Has another rule the first word on `b` in `a`, which is before it in the order of [`rank`]?
fn others_ask(a: &Sized, b: &Sized, setup: &str, out: &[Finding]) -> bool {
    if a.def.vise.is_some() {
        return is_block(&b.def);
    }
    if a.def.mod_jaw.is_some() {
        return is_block(&b.def) || matches!(b.def.accessory, Some(Accessory::StepBlock { .. }));
    }
    // In a soft jaw of a vise it is named with that vise: one time is enough. In its bed, its screw
    // housing or a plain jaw it is named for another fault, and that does not hide this one.
    let block = format!("'{}' stand", b.name);
    let in_a_soft_jaw = |rest: &str| rest.split_once(" mm ").is_some_and(|(_, place)| place.starts_with("in the soft jaw '"));
    let named = |f: &Finding| f.level == Level::Hold && f.setup == setup && f.what.split(&block).skip(1).any(in_a_soft_jaw);
    matches!(a.def.accessory, Some(Accessory::SoftJaw { .. })) && is_block(&b.def) && out.iter().any(named)
}

/// What carries comes before what stands on it.
fn rank(def: &FixtureDef) -> u8 {
    match &def.accessory {
        _ if def.vise.is_some() => 0,
        Some(a) if is_chuck(a) => 1,
        None if def.mod_jaw.is_none() => 2,
        Some(Accessory::RotarySubplate { .. }) => 3,
        None => 4,
        Some(Accessory::SoftJaw { .. }) => 5,
        Some(Accessory::Block { .. } | Accessory::Parallels { .. }) => 7,
        Some(_) => 6,
    }
}

/// "the soft jaw 'J' stands".
fn standing(s: &Sized) -> String {
    let what = match &s.def.accessory {
        Some(Accessory::Parallels { .. }) => return format!("the parallels '{}' stand", s.name),
        Some(Accessory::Block { .. }) => "block",
        Some(Accessory::StepBlock { .. }) => "step block",
        Some(Accessory::StrapClamp { .. }) => "strap clamp",
        Some(Accessory::SoftJaw { .. }) => "soft jaw",
        Some(Accessory::RotarySubplate { .. }) => "rotary subplate",
        Some(_) => "chuck",
        None if s.def.vise.is_some() => "vise",
        None if s.def.mod_jaw.is_some() => "mod vise jaw",
        None => "plate",
    };
    format!("the {what} '{}' stands", s.name)
}
