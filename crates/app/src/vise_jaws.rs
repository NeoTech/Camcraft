//! How high the vise of a setup stands, for the operation pages: a Face says at once when
//! its cut reaches the jaws, and a Contour that reaches the vise gets the lowest Bottom
//! that is free of it. Words only: the collision check judges each path, with or without
//! them. How much of the stock the jaws hold is no concern here: a small grip is normal.
//!
//! Provenance: our own reading of this repo's built-in vise frame (`vise::ViseParams`).

use flecs_ecs::prelude::{Entity, World};

use crate::geometry::{Point3, transform_point};
use crate::machine::Kind;
use crate::operation::{Height, OpParams, SrcRef, resolve_height};
use crate::schema::Operation;
use crate::units;
use crate::verify::{FixturePart, Warning};
use crate::vise::ViseParams;
use crate::vise_grip::jaw_reach;
use crate::{fixture, model, part_in_spindle, posting, setup, setup_align, setup_stock, setup_wcs_flip};

/// A Bottom that the page proposes stands this far over the steel, mm.
const CLEAR: f64 = 0.5;
/// A fixture with more facets than this is not measured on each frame.
const MANY: usize = 20_000;
/// Less than this is the rounding of a sum, mm.
const SAME: f64 = 1e-6;

/// The highest jaw top (world Z) of the built-in vises that hold the stock of `setup`;
/// `None` with no built-in vise. A second vise beside the part does not count, unless none
/// of them stands round the stock.
#[must_use]
pub fn jaw_top_z(world: &World, setup: Option<&str>) -> Option<f64> {
    let tops: Vec<(bool, f64)> = fixture::tagged(world, setup)
        .iter()
        .filter_map(|(_, e)| {
            let vise = fixture::def_of(world, e)?.vise?;
            let pose = model::transform_of(world, e).unwrap_or_default();
            // The frame of a jaw with a grip step stands on the step, not on the floor.
            let top = transform_point(Point3::new(0.0, 0.0, jaw_reach(&vise)), pose.pos, pose.rot).z;
            top.is_finite().then(|| (holds(world, setup, e), top))
        })
        .collect();
    let any = tops.iter().any(|(holds, _)| *holds);
    tops.into_iter().filter(|(holds, _)| *holds || !any).map(|(_, top)| top).reduce(f64::max)
}

/// Does the vise `e` stand round the middle of the setup's stock, seen from above?
fn holds(world: &World, setup: Option<&str>, e: &Entity) -> bool {
    let (Some(stock), Some(steel)) = (setup_stock::effective_stock_aabb(world, setup), model::entity_world_aabb(world, e)) else { return false };
    let (x, y) = (0.5 * (stock.min.x + stock.max.x), 0.5 * (stock.min.y + stock.max.y));
    (steel.min.x..=steel.max.x).contains(&x) && (steel.min.y..=steel.max.y).contains(&y)
}

/// What a Face with its cut at `cut_z` (and `left` on the floor) does to the jaws; `None`
/// while the cut stays over them. The cutter goes past the edge of the stock, so it meets
/// a jaw that stands as high.
#[must_use]
pub fn face_advice(world: &World, setup: Option<&str>, cut_z: Height, left: f64) -> Option<String> {
    let cut = resolve_height(world, setup, None, cut_z)? + left.max(0.0);
    let under = jaw_top_z(world, setup)? - cut;
    let u = units::of(world);
    let how = if under.abs() <= SAME { "at their top".to_owned() } else { format!("{} {} under their top", units::len(under, u, 3), u.suffix()) };
    (under >= -SAME).then(|| format!("The cut reaches the vise jaws ({how}). Raise the stock above the jaws on the row of the vise, or cut less deep."))
}

/// The program Z of the world Z `z_world` in the work offset of `setup`,
/// or `None` where no work offset may be claimed: the setup's WCS is
/// turned or flipped in Z, the setup holds the part in the spindle (each
/// operation then posts at its tool's table-station offset), or its work
/// is not judged as a mill's. With no WCS placed, the post writes the
/// origin as 0, and so does this.
#[must_use]
pub fn program_z(world: &World, setup: Option<&str>, z_world: f64) -> Option<f64> {
    let upright = setup::wcs_entity(world, setup)
        .and_then(|e| model::transform_of(world, &e))
        .is_none_or(|t| setup_align::is_identity_rot(t.rot));
    let flipped = setup_wcs_flip::of_setup(world, setup)[2];
    let in_spindle = part_in_spindle::active(world, setup);
    let mill = part_in_spindle::work_kind(world, setup) == Kind::Mill;
    let z = z_world - posting::wcs_context(world, setup).1[2];
    (upright && !flipped && !in_spindle && mill && z.is_finite()).then_some(z)
}

/// The top of an upright built-in vise and the name of what is highest there.
fn top_of(world: &World, e: &Entity, vise: &ViseParams) -> Option<(f64, &'static str)> {
    let pose = model::transform_of(world, e).unwrap_or_default();
    let axis = transform_point(Point3::new(0.0, 0.0, 1.0), Point3::ZERO, pose.rot);
    if !axis.is_finite() || (axis.z - 1.0).abs() > 1e-12 {
        return None;
    }
    let (jaws, housing) = (jaw_reach(vise), vise.housing_height - vise.seat_height());
    let top = pose.pos.z + jaws.max(housing);
    top.is_finite().then_some((top, if housing > jaws { "housing" } else { "jaws" }))
}

/// The lowest Bottom of a Contour that is free of the vise, when `bottom` is not: in the
/// frame of the "Fixed value" of the Bottom row. Where another fixture stands higher than
/// the vise, or the vise is tilted, no number is given: that fixture is named.
#[must_use]
pub fn contour_advice(world: &World, setup: Option<&str>, src: &SrcRef, bottom: Height) -> Option<String> {
    let cut = resolve_height(world, setup, Some(src), bottom).filter(|z| z.is_finite())?;
    let steel = fixture::tagged(world, setup);
    let vise_of = |e: &Entity| fixture::def_of(world, e).and_then(|f| f.vise);
    let held = steel.iter().any(|(_, e)| vise_of(e).is_some() && holds(world, setup, e));
    let (mut high, mut what, mut other) = (f64::NEG_INFINITY, "jaws", Vec::new());
    for (name, e) in steel {
        // A vise beside the part is an obstacle like another fixture.
        let Some(vise) = vise_of(&e).filter(|_| !held || holds(world, setup, &e)) else {
            let small = model::facets_of(world, &e).is_some_and(|f| f.len() <= MANY);
            let top = small.then(|| model::entity_world_aabb(world, &e)).flatten().map(|b| b.max.z).filter(|z| z.is_finite());
            other.push((name, top.unwrap_or(f64::INFINITY)));
            continue;
        };
        match top_of(world, &e, &vise) {
            None => other.push((name, f64::INFINITY)),
            Some((top, highest)) if top > high => (high, what) = (top, highest),
            Some(_) => {}
        }
    }
    // What stands lower than the vise, as parallels do, limits no Bottom over it.
    let over: Vec<String> = other.into_iter().filter(|(_, top)| *top > high.max(cut) + SAME).map(|(name, _)| name).collect();
    if !over.is_empty() {
        return Some(format!("Check the clearance at {} before you set Bottom.", over.join(", ")));
    }
    if cut > high + SAME {
        return None;
    }
    let z = program_z(world, setup, high)?;
    let u = units::of(world);
    let what = if what == "housing" { "The vise housing reaches" } else { "The jaws reach" };
    Some(format!("{what} up to Z {}. Set Bottom to {} {} or higher (fixed value).", units::len(z, u, 3), units::len(z + CLEAR, u, 3), u.suffix()))
}

/// `message`, the words of a hit on the fixtures `names`, with the free Bottom when the
/// flutes of an upright Contour hit a built-in vise.
pub(crate) fn with_bottom(world: &World, setup: Option<&str>, op: &Operation, hit: &Warning, names: &[String], message: String) -> String {
    let flutes = matches!(hit, Warning::FixtureHit { fixture_part: FixturePart::Flute, .. });
    let OpParams::Contour { bottom_z, tilt: None, .. } = &op.params else { return message };
    let vise = |n: &String| model::find_by_name(world, n).and_then(|e| fixture::def_of(world, &e)).is_some_and(|f| f.vise.is_some());
    if !flutes || !names.iter().any(vise) {
        return message;
    }
    match contour_advice(world, setup, &op.src, *bottom_z) {
        Some(advice) => format!("{message}. {advice}"),
        None => message,
    }
}
