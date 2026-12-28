//! The room for parallels under the stock in one built-in vise: read once from the
//! document, then asked for each pair of bars. The page shows these answers beside the
//! sizes, and the command that raises the stock (`vise_raise`) takes the same fit. An
//! answer is no promise: the command judges the whole setup.
//!
//! Provenance: our own reading of this repo's vise frame and held stock; parallels under
//! a part in a vise are public shop practice.

use flecs_ecs::prelude::World;

use super::accessory::Lift;
use super::vise_refit::own_steel;
use crate::accessory::{self, Accessory, ParallelsFit, Rise};
use crate::commands::{CommandError, MoveFixture, SetVise};
use crate::fixture_library::ParallelSize;
use crate::geometry::Aabb;
use crate::held_stock::{self, Held};
use crate::schema::Location;
use crate::seat_check::facts::vise_facts;
use crate::vise::ViseParams;
use crate::vise_grip::{self, Rails};
use crate::{fixture, model, vise_print};

/// What lies in the vise: the machined stock, or the box of the setup's own.
enum Lies {
    Held(Held),
    Own(Aabb),
}

/// One vise with the stock in it.
pub struct Room {
    vise: String,
    params: ViseParams,
    at: Location,
    stock: Lies,
}

/// The vise closed on what it then holds, the bars in it, and how far the stock then
/// stands over the jaws.
type Fitted = (ViseParams, ParallelsFit, f64);

impl Room {
    fn read(world: &World, setup: Option<&str>, vise: &str) -> Result<Self, CommandError> {
        let entity = model::find_by_name(world, vise).ok_or_else(|| CommandError::NotFound(vise.to_owned()))?;
        let params = fixture::def_of(world, &entity)
            .and_then(|d| d.vise)
            .ok_or_else(|| CommandError::Invalid(format!("'{vise}' is not a built-in vise")))?;
        // A grip jaw's frame z = 0 is its ledge, not the floor: a fit from
        // the floor would stand the stock clear of the jaws (#1274 review).
        if params.seat_height() > 0.0 {
            return Err(CommandError::Invalid(format!(
                "'{vise}' is a grip-jaw vise: it seats the stock on its steps, parallels do not go under it"
            )));
        }
        let at = model::transform_of(world, &entity).unwrap_or_default();
        let stock = match held_stock::held(world, setup).map_err(|e| named(vise, &e))? {
            Some(h) => Lies::Held(h),
            None => Lies::Own(
                model::stock_world_aabb_for(world, setup)
                    .ok_or_else(|| CommandError::Needs(crate::vise_fit::no_stock_message(setup, "the parallels under")))?,
            ),
        };
        Ok(Self { vise: vise.to_owned(), params, at, stock })
    }

    fn whole(&self) -> Result<Aabb, String> {
        match &self.stock {
            Lies::Held(h) => h.whole(),
            Lies::Own(b) => Ok(*b),
        }
    }

    /// How far the stock stands over the jaws when it lies on the vise floor.
    ///
    /// # Errors
    /// The stock has no size.
    pub fn on_floor(&self) -> Result<f64, String> {
        self.whole().map(|b| b.max.z - b.min.z - self.params.jaw_height)
    }

    /// Bars `thickness` thick and `length` long under the stock.
    fn fit(&self, thickness: f64, length: f64, rise: Rise) -> Result<Fitted, String> {
        let (stock, params, at) = match &self.stock {
            // #8305: the jaws close on what they hold once the pair lifts the part.
            Lies::Held(h) => {
                let (all, rails) = (h.whole()?, Rails { thickness, length, along: 0.0 });
                let jaw = self.params.jaw_height;
                let first = vise_grip::on_parallels(h, &self.params, &self.at, rails, rise.above(jaw, all.max.z - all.min.z)?)?;
                match rise {
                    Rise::Above(_) => first,
                    // The bars can touch higher than the lowest point of a cut part.
                    Rise::Bars(_) => {
                        let again = vise_grip::on_parallels(h, &self.params, &self.at, rails, rise.above(jaw, all.max.z - first.0.min.z)?)?;
                        if (again.0.min.z - first.0.min.z).abs() > held_stock::TOL {
                            return Err("the part lies at another height as the jaws close on it".to_owned());
                        }
                        again
                    }
                }
            }
            Lies::Own(b) => (*b, self.params.clone(), self.at),
        };
        let fit = accessory::fit_parallels(&at, &params, &stock, thickness, rise)?;
        let above = stock.max.z - fit.vise.pos.z - params.jaw_height;
        Ok((params, fit, above))
    }

    /// How far the stock stands over the jaws with bars of `size` under it, or why the
    /// vise does not take them.
    ///
    /// # Errors
    /// Why not, in words.
    pub fn above(&self, size: ParallelSize) -> Result<f64, String> {
        let Accessory::Parallels { height, thickness, length, .. } = size.accessory() else { return Err("no parallels".to_owned()) };
        self.fit(thickness, length, Rise::Bars(height)).map(|(_, _, above)| above)
    }

    /// How high bars of this thickness and length are when the stock stands `above` mm over
    /// the jaws.
    ///
    /// # Errors
    /// Why not, in words.
    pub fn height(&self, size: ParallelSize, above: f64) -> Result<f64, String> {
        let Accessory::Parallels { thickness, length, .. } = size.accessory() else { return Err("no parallels".to_owned()) };
        self.fit(thickness, length, Rise::Above(above)).map(|(_, fit, _)| fit.height)
    }
}

fn named(vise: &str, why: &str) -> CommandError {
    CommandError::Invalid(format!("parallels in '{vise}': {why}"))
}

/// The room of `vise` for the page, and the bars in it that a step made for it.
pub struct Choice {
    pub room: Room,
    pub pair: Option<Accessory>,
    /// The user chose the pair by its size (`vise_print::chosen`).
    pub chosen: bool,
}

/// What the user can choose for `vise` now.
///
/// # Errors
/// Nothing can go under the stock there, or steel of the user stands in the vise: by name.
pub fn choice(world: &World, setup: Option<&str>, vise: &str) -> Result<Choice, String> {
    let room = Room::read(world, setup, vise).map_err(|e| if let CommandError::Invalid(why) = e { why } else { e.to_string() })?;
    let facts = vise_facts(world, setup);
    let fact = facts.iter().find(|f| f.vise == vise).ok_or_else(|| format!("'{vise}' is not in this setup"))?;
    let own = own_steel(world, &facts, fact)?;
    let pair = own.as_ref().and_then(|n| fixture::def_of(world, &model::find_by_name(world, n)?)?.accessory);
    Ok(Choice { room, pair, chosen: own.is_some_and(|n| vise_print::chosen(world, &n)) })
}

/// The vise, and its setup, that a step of CamCraft made the parallels `steel` for, while
/// they stand in it.
#[must_use]
pub fn vise_of(world: &World, steel: &str) -> Option<(Option<String>, String)> {
    let setup = model::find_by_name(world, steel).and_then(|e| fixture::def_of(world, &e))?.setup;
    let vises = fixture::tagged(world, setup.as_deref()).into_iter();
    let vise = vises.map(|(n, _)| n).find(|n| vise_print::owns(world, n, steel))?;
    Some((setup, vise))
}

/// The parallels, their pose and the vise's drop for an under-stock fit.
pub(super) fn fit_under_stock(
    world: &World,
    params: &Accessory,
    setup: Option<&str>,
    vise: &str,
    rise: Rise,
) -> Result<(Accessory, Location, Option<Lift>), CommandError> {
    let Accessory::Parallels { thickness, length, .. } = *params else {
        return Err(CommandError::Invalid(format!(
            "only parallels fit under the stock in a vise, not a {}",
            params.label().to_lowercase()
        )));
    };
    let room = Room::read(world, setup, vise)?;
    let (closed, fit, _) = room.fit(thickness, length, rise).map_err(|e| named(&room.vise, &e))?;
    let fitted = Accessory::Parallels { height: fit.height, thickness, length, spacing: fit.spacing };
    let jaws = if closed == room.params { None } else { Some(SetVise::new(world, vise, closed)?) };
    let lift = Lift { jaws, drop: MoveFixture::locating(world, vise, fit.vise)? };
    Ok((fitted, fit.parallels, Some(lift)))
}

#[cfg(test)]
#[path = "parallels_in_vise_tests.rs"]
mod tests;
