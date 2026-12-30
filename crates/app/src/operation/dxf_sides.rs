//! When the nesting of a drawing gives `Side::Auto` to a chain of an operation (#9675, #10159).
//!
//! The nesting counts each closed contour round a chain. It does not know a contour that is open,
//! and it does not know if a contour round the chain is an outline of the part or a sheet frame. So
//! Auto gives a side only while each contour of the drawing is closed, the operation cuts each
//! contour round the chain, and no two of them lie on each other. An operation that takes the whole
//! drawing states no contour by itself: there, contours that stand in each other three deep ask
//! too. Each other chain asks, and the text names the contour that is in doubt.
//!
//! Provenance: our own rule over our own sketch chains; no vendor material.

use std::collections::{HashMap, HashSet};

use flecs_ecs::prelude::World;

use crate::geometry::sketch_chains::{turned, ChainId, SketchChains, Taken, Turned};
use crate::sketch_data::SketchData;

use super::dxf_outline::{unsure_role, Place};
use super::dxf_way_out::{CONTOUR, CONTOUR_TURNED, CONTOUR_TURNED_DEEP};
use super::{FeatureSel, SrcRef};

/// Asks for each chain that `src` takes if its Auto side is sure. It keeps the answers for the last
/// drawing, so a walk of a profile reads its outlines one time.
pub(super) struct AutoSides<'a> {
    src: &'a SrcRef,
    last: Option<Drawing>,
}

struct Drawing {
    name: String,
    open: Option<String>,
    turned: HashMap<ChainId, Turned>,
    /// Contours stand in each other three deep, so one can be an island in a hole.
    deep: bool,
}

impl<'a> AutoSides<'a> {
    pub(super) fn of(src: &'a SrcRef) -> Self {
        Self { src, last: None }
    }

    fn read(&mut self, world: &World, name: &str) -> Option<&Drawing> {
        if self.last.as_ref().is_none_or(|d| d.name != name) {
            let (_, sketch) = crate::sketch::find(world, name)?;
            let chains = sketch.data.chains();
            let turned = match self.src {
                SrcRef::Selection(_) => turned(chains, Taken::Picked(&self.picked(name, chains))),
                _ => turned(chains, Taken::Whole),
            };
            self.last = Some(Drawing { name: name.to_owned(), open: unsure_role(&sketch.data), turned, deep: three_deep(chains) });
        }
        self.last.as_ref()
    }

    /// The closed chains of the profile `name` that the selection picks, by themselves or by layer.
    fn picked(&self, name: &str, chains: &SketchChains) -> HashSet<ChainId> {
        let SrcRef::Selection(items) = self.src else { return HashSet::new() };
        let mut ids = HashSet::new();
        for item in items.iter().filter(|g| g.entity == name) {
            match &item.feature {
                FeatureSel::SketchChain(id) => {
                    ids.insert(*id);
                }
                FeatureSel::SketchLayer(layer) => ids.extend(chains.closed.iter().filter(|c| c.layer == *layer).map(|c| c.id)),
                _ => {}
            }
        }
        ids
    }

    /// The open contour of the profile `name` that makes each Auto side of it unsure.
    pub(super) fn open(&mut self, world: &World, name: &str) -> Option<String> {
        self.read(world, name)?.open.clone()
    }

    /// Why Auto has no side for the chain `id`, and the ways out of a 2D Contour; `None` when it has.
    pub(super) fn question(&mut self, world: &World, name: &str, id: ChainId) -> Option<(String, &'static str)> {
        if let Some(why) = self.open(world, name) {
            return Some((why, CONTOUR));
        }
        let why = self.turned(world, name, id)?;
        let deep = self.read(world, name).is_some_and(|d| d.deep);
        Some((why, if deep { CONTOUR_TURNED_DEEP } else { CONTOUR_TURNED }))
    }

    /// Why a contour round the chain `id` can turn its side round, and what to do in the drawing or
    /// with the picks; `None` when each contour round it is sure.
    pub(super) fn turned(&mut self, world: &World, name: &str, id: ChainId) -> Option<String> {
        let why = *self.read(world, name)?.turned.get(&id)?;
        let (_, sketch) = crate::sketch::find(world, name)?;
        Some(text(&sketch.data, why))
    }
}

fn three_deep(chains: &SketchChains) -> bool {
    chains.closed.iter().any(|c| c.nesting.as_ref().is_ok_and(|n| n.depth >= 2))
}

/// Each closed chain of `data` in or on a contour that is drawn twice, and the text for it. This
/// needs no operation, so `list_features` shows it too.
pub(crate) fn drawn_twice(data: &SketchData) -> HashMap<ChainId, String> {
    let all: HashSet<ChainId> = data.chains().closed.iter().map(|c| c.id).collect();
    turned(data.chains(), Taken::Picked(&all)).into_iter().map(|(id, why)| (id, text(data, why))).collect()
}

/// The contour `id` with its layer and its size.
fn contour(data: &SketchData, id: ChainId) -> String {
    let Some(chain) = data.chains().find(id) else { return "a contour".into() };
    let place = chain.bounds().map(|(lo, hi)| format!(", {}", Place::of(data).span(lo, hi))).unwrap_or_default();
    format!("the closed contour on layer '{}'{place}", chain.layer())
}

/// The words must not lead to a frame that is picked: then each contour round the chain is cut, and
/// its side is the turned one.
fn text(data: &SketchData, why: Turned) -> String {
    match why {
        Turned::Twice { outer, inner } => format!(
            "two contours lie on each other, so the outline can be drawn twice: {}, and {}. Take one of the two out of the drawing.",
            contour(data, outer),
            contour(data, inner)
        ),
        Turned::NotTaken { outer, more } => {
            let more = match more {
                0 => String::new(),
                1 => " One more contour round it is not cut.".to_owned(),
                n => format!(" {n} more contours round it are not cut."),
            };
            format!(
                "a contour that this operation does not cut stands round it: {}.{more} If that contour is a frame, take it out of the \
                 drawing. Do not pick a frame: it turns the sides round. If it is an outline of the part that this operation cuts \
                 too, pick it also.",
                contour(data, outer)
            )
        }
        Turned::Whole { outer } => format!(
            "the operation takes the whole drawing, and the outermost contour can be a frame: {}. If it is a frame, take it out of \
             the drawing. Do not pick a frame: it turns the sides round. If it is an outline of the part, pick the layers or the \
             chains to cut, and not the whole drawing.",
            contour(data, outer)
        ),
    }
}
