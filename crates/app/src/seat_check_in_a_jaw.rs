//! A block that stands in a jaw of a built-in vise which the seat check did not read (#10009,
//! `seat_check`): a vise with no stock in it, a tilted one, or one beside a stock that cannot
//! be read. On the machine the block stands against the jaw, nearer to the cut than it is
//! drawn, so the cutter can go into it.
//!
//! - **The same steel and the same words** as for a vise that holds the stock: the blocks are
//!   those of `soft::shims_between`, a plain jaw is read by `Shim::jaw` and soft jaws by
//!   `soft::out_of_place`. No stock is given, so no block carries anything here.
//! - **One time for each block**: a block that the seat has named in a jaw is not named again.
//! - **No seat is offered**, as there: no step moves the block out of the jaw, and a vise that
//!   goes up to the stock can go into the block.
//! - **In the frame of the vise**: each piece is read as it stands from the vise, so a tilted
//!   vise has the same rule as an upright one.
//! - **Not read here**: parallels, and the jaws of a mod vise (#9966, #9984).
//!
//! Provenance: our own geometry over `seat_check_jaw`.

use flecs_ecs::prelude::World;

use super::{Finding, Steel, bed, shims, soft};
use crate::accessory::Accessory;
use crate::geometry::{Aabb, Point3, quat_conjugate, quat_mul, transform_inverse_point, transform_point};
use crate::held_stock::{Plan, TOL};
use crate::schema::{FixtureDef, Location};
use crate::{fixture, model};

/// A vise, a block or a soft jaw, and where it stands in the setup.
struct Drawn {
    name: String,
    def: FixtureDef,
    at: Location,
}

/// A block in a jaw: its name, what to say of it, and what to do.
struct InJaw {
    block: String,
    what: String,
    advice: String,
}

/// Name each block in a jaw of a vise of setup `declared`, whose stock is from `from`, where
/// the seat has not named it.
pub(super) fn judge(world: &World, declared: Option<&str>, from: &str, out: &mut Vec<Finding>) {
    let setup = declared.unwrap_or_default();
    let read = |d: &FixtureDef| d.vise.is_some() || matches!(d.accessory, Some(Accessory::Block { .. } | Accessory::SoftJaw { .. }));
    let drawn: Vec<Drawn> = fixture::tagged(world, declared)
        .into_iter()
        .filter_map(|(name, e)| {
            let def = fixture::def_of(world, &e).filter(read)?;
            Some(Drawn { name, def, at: model::transform_of(world, &e).unwrap_or_default() })
        })
        .collect();
    for v in drawn.iter().filter(|d| d.def.vise.is_some()) {
        for found in in_a_jaw(&drawn, v) {
            let named = format!("the block '{}' stands ", found.block);
            if out.iter().any(|f| bed::is_hold_on(f, &v.name, setup) && f.what.contains(&named)) {
                continue;
            }
            bed::say(out, (&v.name, setup, from), found.what, &found.advice, |_| true);
        }
    }
}

/// The blocks of `drawn` that stand in a jaw of the vise `v`, or in a soft jaw between its jaws.
fn in_a_jaw(drawn: &[Drawn], v: &Drawn) -> Vec<InJaw> {
    let Some(p) = v.def.vise.as_ref() else { return Vec::new() };
    let steel: Vec<Steel> = drawn.iter().filter(|d| d.def.vise.is_none()).map(|d| seen_from(&v.at, d)).collect();
    let own = Steel { name: v.name.clone(), def: v.def.clone(), at: Location::default(), solid: None, outline: None, mesh: None };
    let plan = Plan::WORLD;
    let jaws = soft::in_the_jaws(&steel, &own, p, &plan);
    let told = |t: &shims::Shim| {
        if !jaws.is_empty() {
            return soft::out_of_place(t, &own, p, &plan, &jaws);
        }
        let what = || format!("the block '{}' stands {:.3} mm in a jaw", t.steel.name, t.jaw);
        (t.jaw > TOL).then(|| (what(), "stand the block between the jaws".to_owned()))
    };
    let blocks = soft::shims_between(&steel, None, &own, p, &plan, &jaws);
    blocks.iter().filter_map(|t| told(t).map(|(what, advice)| InJaw { block: t.steel.name.clone(), what, advice })).collect()
}

/// `d` as it stands in the frame of a vise at `vise`.
fn seen_from(vise: &Location, d: &Drawn) -> Steel {
    let at = Location { pos: transform_inverse_point(d.at.pos, vise.pos, vise.rot), rot: quat_mul(quat_conjugate(vise.rot), d.at.rot) };
    // Only a soft jaw is asked for its box: its frame is at its face, its body behind it.
    let solid = match d.def.accessory {
        Some(Accessory::SoftJaw { width, height, thickness, .. }) => Some(box_of(&at, [width, thickness, height])),
        _ => None,
    };
    Steel { name: d.name.clone(), def: d.def.clone(), at, solid, outline: None, mesh: None }
}

/// The box round a soft jaw of `width`, `thickness` and `height` that stands at `at`.
fn box_of(at: &Location, [width, thickness, height]: [f64; 3]) -> Aabb {
    let far = f64::INFINITY;
    let (mut min, mut max) = (Point3::new(far, far, far), Point3::new(-far, -far, -far));
    for k in 0..8 {
        let pick = |bit: i32, a: f64, b: f64| if k & bit == 0 { a } else { b };
        let corner = Point3::new(pick(1, -0.5, 0.5) * width, pick(2, 0.0, thickness), pick(4, 0.0, height));
        let q = transform_point(corner, at.pos, at.rot);
        min = Point3::new(min.x.min(q.x), min.y.min(q.y), min.z.min(q.z));
        max = Point3::new(max.x.max(q.x), max.y.max(q.y), max.z.max(q.z));
    }
    Aabb { min, max }
}
