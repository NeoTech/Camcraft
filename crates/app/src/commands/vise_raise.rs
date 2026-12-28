//! The stock raised in a vise: its top stands a typed height over the jaws, or it lies on
//! the bars that the user chose ([`Under`]). A pair
//! of parallels goes under it, or takes the place of the pair that is there, and
//! the vise goes down to suit. One undo step.
//!
//! - **The stock stays where it is.** The part, its work zero and its operations do
//!   not move: the vise and the parallels do.
//! - **Only a pair that CamCraft made for this vise** is changed or taken out
//!   (`vise_refit::own_steel`). Each other thing that reaches into the room between the
//!   jaws, or that a second vise has too, stops the step by its name.
//! - **The height that the vise floor gives** takes the pair out again, with the delete
//!   that the user has: a model that a stock or an operation names stays.
//! - **On what the stock lies**, before and after, is said by the seat check
//!   (`seat_check::facts`), or by nobody.
//! - **Refused by name**: a lower height than on the floor, a grip-jaw vise, a pair
//!   that does not fit between the jaws, and each result that
//!   is not right as a whole setup (`rehearsal`).
//!
//! Provenance: our own composition of the parallels fit (`accessory`) and the
//! fixture commands; parallels under a part in a vise are public shop practice.

use flecs_ecs::prelude::World;

use super::parallels_in_vise::fit_under_stock;
use super::rehearsal::{Placed, Rehearsal, placed_in};
use super::vise_refit::own_steel;
use crate::accessory::{Accessory, Rise};
use crate::commands::{AccessoryPlacement, BatchCommand, Command, CommandError, DeleteEntity, InsertAccessory, MoveFixture, SetAccessory};
use crate::fixture_library::ParallelSize;
use crate::held_stock::{self, Plan, TOL};
use crate::seat_check::facts::{On, ViseFact, vise_facts};
use crate::vise_print::Marks;

/// What the user asks for under the stock.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Under {
    /// Its top stands this far over the jaws, mm: the height of the bars follows.
    Above(f64),
    /// The same with bars of this thickness and length.
    Fit(ParallelSize, f64),
    /// These bars, which the user has: how far it stands over the jaws follows.
    Pair(ParallelSize),
    /// Nothing: it lies on the vise floor.
    Floor,
}

/// See the module.
pub struct RaiseInVise {
    batch: BatchCommand,
    above: Option<f64>,
    pair: Option<String>,
    height: Option<f64>,
    now: Option<On>,
    was: Option<On>,
    moved: Vec<String>,
}

impl RaiseInVise {
    /// Stand the top of the stock of `setup` `above` mm over the jaws of `vise`.
    pub fn new(world: &World, setup: Option<&str>, vise: &str, above: f64) -> Result<Self, CommandError> {
        Self::on(world, setup, vise, Under::Above(above))
    }

    /// The stock of `setup` in `vise` lies on what `under` says.
    pub fn on(world: &World, setup: Option<&str>, vise: &str, under: Under) -> Result<Self, CommandError> {
        let placed = placed_in(world, setup);
        let v = placed.iter().find(|p| p.name == vise).ok_or_else(|| CommandError::NotFound(vise.to_owned()))?;
        let refused = |why: &str| CommandError::Invalid(format!("'{vise}': {why}"));
        let p = v.def.vise.as_ref().ok_or_else(|| refused("is not a built-in vise"))?;
        Plan::of(&v.at).ok_or_else(|| refused("is tilted: stand it upright first"))?;
        let facts = vise_facts(world, setup);
        let fact = facts.iter().find(|f| f.vise == vise).ok_or_else(|| refused("is not in this setup"))?;
        let own = own_steel(world, &facts, fact).map_err(CommandError::Invalid)?;
        let bars = |o: &&Placed| own.as_deref() == Some(o.name.as_str()) && matches!(o.def.accessory, Some(Accessory::Parallels { .. }));
        let pair = placed.iter().find(bars);
        if let Some(other) = own.as_deref().filter(|_| pair.is_none()) {
            return Err(refused(&format!("'{other}' stands in it: take it out first")));
        }
        let lies = |f: &ViseFact| f.sound().map(|s| s.on.clone());
        let was = lies(fact);
        let mut r = Rehearsal::of(world, setup);
        for o in std::iter::once(v).chain(pair) {
            r.keeps_its_shape(&o.name)?;
        }
        let mut bars = pair.map(|p| p.name.clone());
        let (label, height) = match pair {
            None => {
                let vise = vise.to_owned();
                let (params, to) = match under {
                    Under::Above(above) => {
                        let params = Accessory::default_of("parallels").ok_or_else(|| refused("no parallels are known"))?;
                        (params, AccessoryPlacement::UnderStockInVise { vise, above })
                    }
                    Under::Fit(size, above) => (size.accessory(), AccessoryPlacement::UnderStockInVise { vise, above }),
                    Under::Pair(size) => (size.accessory(), AccessoryPlacement::PairInVise { vise }),
                    Under::Floor => return Err(refused("no parallels stand in it")),
                };
                let insert = InsertAccessory::new(world, &params, setup, to)?;
                let height = height_of(insert.params());
                bars = Some(insert.name().to_owned());
                r.run(insert);
                ("raise the stock on parallels", height)
            }
            Some(pair) => {
                // On the floor of the vise again: the pair goes.
                let stock = held_stock::box_to_hold(world, setup, "the vise to").map_err(|e| refused(e.message()))?;
                let floor = stock.max.z - stock.min.z - p.jaw_height;
                let down = match under {
                    Under::Above(above) | Under::Fit(_, above) => (above - floor).abs() <= TOL,
                    Under::Pair(_) => false,
                    Under::Floor => true,
                };
                if p.seat_height() == 0.0 && down {
                    let mut at = v.at;
                    at.pos.z = stock.min.z;
                    // It keeps the count of its mesh, so that an undo gives the very same one back.
                    r.run(DeleteEntity::unreferenced(world, &pair.name)?);
                    r.run(MoveFixture::locating(r.world(), vise, at)?);
                    ("put the stock on the vise floor", None)
                } else {
                    let there = pair.def.accessory.clone().ok_or_else(|| refused("no parallels stand in it"))?;
                    let (params, rise) = match under {
                        Under::Above(above) => (there, Rise::Above(above)),
                        Under::Fit(size, above) => (size.accessory(), Rise::Above(above)),
                        Under::Pair(size) => (size.accessory(), Rise::Bars(size.height)),
                        Under::Floor => return Err(refused("the part lies on the step of its jaws")),
                    };
                    let (fitted, at, lift) = fit_under_stock(world, &params, setup, vise, rise)?;
                    let height = height_of(Some(&fitted));
                    r.run(SetAccessory::new(world, &pair.name, fitted)?);
                    r.run(MoveFixture::locating(r.world(), &pair.name, at)?);
                    if let Some(lift) = lift {
                        if let Some(jaws) = lift.jaws {
                            r.run(jaws);
                        }
                        r.run(lift.drop);
                    }
                    ("raise the stock on parallels", height)
                }
            }
        };
        let vises = [vise.to_owned()];
        r.settle(&vises);
        if let Some(pair) = pair.filter(|_| height.is_some()) {
            // The bars that stand there now are the ones the user chose, or no longer.
            let mark = Marks::of_steel(r.world(), vise, &pair.name).choose(matches!(under, Under::Pair(_)));
            r.run(mark);
        }
        if let Some((_, why)) = r.wrong(&vises) {
            return Err(CommandError::Invalid(format!("the stock would not stand right in '{vise}': {why}")));
        }
        let facts = vise_facts(r.world(), setup);
        let fact = facts.iter().find(|f| f.vise == vise);
        let (now, above) = (fact.and_then(lies), fact.and_then(|f| f.above));
        let moved = r.moved();
        Ok(Self { batch: BatchCommand::new(label, r.into_steps()), above, pair: bars.filter(|_| height.is_some()), height, now, was, moved })
    }

    /// How far the top of the stock then stands over the jaws.
    #[must_use]
    pub fn above(&self) -> Option<f64> {
        self.above
    }

    /// The parallels that the stock then lies on.
    #[must_use]
    pub fn pair(&self) -> Option<&str> {
        self.pair.as_deref()
    }

    /// How high the parallels in the vise then are; `None` without a pair.
    #[must_use]
    pub fn height(&self) -> Option<f64> {
        self.height
    }

    /// On what the stock then lies, by the seat check; `None` when it does not say so.
    #[must_use]
    pub fn now(&self) -> Option<&On> {
        self.now.as_ref()
    }

    /// On what the stock lay before; `None` when the seat check does not say so.
    #[must_use]
    pub fn was(&self) -> Option<&On> {
        self.was.as_ref()
    }

    /// Each fixture that the step moves, changes, puts in or takes out.
    #[must_use]
    pub fn moved(&self) -> &[String] {
        &self.moved
    }
}

fn height_of(a: Option<&Accessory>) -> Option<f64> {
    match a {
        Some(Accessory::Parallels { height, .. }) => Some(*height),
        _ => None,
    }
}

impl Command for RaiseInVise {
    fn apply(&self, world: &World) {
        self.batch.apply(world);
    }

    fn invert(&self, world: &World) {
        self.batch.invert(world);
    }
}

#[cfg(test)]
#[path = "vise_raise_tests.rs"]
mod tests;
