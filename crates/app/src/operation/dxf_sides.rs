//! When the nesting of a drawing gives `Side::Auto` to a chain of an operation (#9675, #10159).
//!
//! The nesting counts each closed contour round a chain. It does not know a contour that is open,
//! and it does not know if a contour round the chain is an outline of the part or a sheet frame. So
//! Auto gives a side only while each contour of the drawing is closed, the operation cuts each
//! contour round the chain, and no two of them lie on each other. An operation that takes the whole
//! drawing states no contour by itself: there, contours that stand in each other three deep ask
//! too. Each other chain asks, and the text names the contour that is in doubt. An outline that is only
//! a HATCH has its own rule (`dxf_hatch`). [`Reason`] says which question an operation tells first.
//!
//! Provenance: our own rule over our own sketch chains; no vendor material.

use std::collections::{HashMap, HashSet};

use flecs_ecs::prelude::World;

use crate::geometry::sketch_chains::{turned, ChainId, SketchChainRef, SketchChains, Taken, Turned};
use crate::sketch_data::SketchData;

use super::dxf_outline::{unsure_role, Place};
use super::dxf_way_out::{CONTOUR, CONTOUR_TURNED, CROSSING, HATCH};
use super::{dxf_hatch, FeatureSel, SrcRef};

/// Why Auto has no side for a chain, in the order in which an operation tells it. A person does what
/// the text says, and a stated side ends each question. So a fault that a side does not repair is told
/// before the question for the side, over all contours and all drawings of the operation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Reason {
    /// Closed contours cross or touch. No text offers a side here, also not that of a 2D Chamfer.
    Crossing,
    /// The drawing has a contour that is not closed.
    Open,
    /// The chain stands in a HATCH that no contour draws (#10168).
    Hatch,
    /// A contour is drawn twice, or the operation takes a whole drawing that can have a frame.
    Turned,
    /// A contour round the chain is not cut: the person says if the chain is a hole or a part.
    NotCut,
}

impl Reason {
    /// A fault of the drawing. It also counts at a chain that has its own side, while an other one asks.
    pub(super) fn of_the_drawing(self) -> bool {
        self <= Self::Hatch
    }
}

/// What an operation tells of all its `doubts`: the first one of the first [`Reason`].
pub(super) fn first(doubts: Vec<(Reason, String)>) -> Option<(Reason, String)> {
    doubts.into_iter().min_by_key(|(reason, _)| *reason)
}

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
}

impl<'a> AutoSides<'a> {
    pub(super) fn of(src: &'a SrcRef) -> Self {
        Self { src, last: None }
    }

    fn read(&mut self, world: &World, name: &str) -> Option<&Drawing> {
        if self.last.as_ref().is_none_or(|d| d.name != name) {
            let (_, sketch) = crate::sketch::find(world, name)?;
            let chains = sketch.data.chains();
            let picked = matches!(self.src, SrcRef::Selection(_)).then(|| self.picked(name, chains));
            let turned = turned(chains, picked.as_ref().map_or(Taken::Whole, Taken::Picked));
            self.last = Some(Drawing { name: name.to_owned(), open: unsure_role(&sketch.data), turned });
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

    /// Why Auto has no side for the closed `chain`, with the ways out of a 2D Contour; `None` when it has.
    /// [`Reason::NotCut`] has no way out here: it depends on all chains of the operation (`dxf_answer`).
    pub(super) fn doubt(&mut self, world: &World, name: &str, chain: SketchChainRef<'_>) -> Option<(Reason, String)> {
        let unsure = "cannot determine inside vs outside automatically";
        if let Err(e) = chain.nesting()? {
            return Some((Reason::Crossing, format!("{unsure} ({e}). {CROSSING}")));
        }
        let (reason, why, way_out) = if let Some(why) = self.open(world, name) {
            (Reason::Open, why, CONTOUR)
        } else if let Some(why) = dxf_hatch::unsure_in(world, name, chain.id()) {
            (Reason::Hatch, why, HATCH)
        } else {
            match self.turned(world, name, chain.id())? {
                (Reason::NotCut, why) => return Some((Reason::NotCut, format!("{unsure}, because {why}"))),
                (reason, why) => (reason, why, CONTOUR_TURNED),
            }
        };
        Some((reason, format!("{unsure}, because {why} {way_out}")))
    }

    /// Why a contour round the chain `id` can turn its side round; `None` when each contour round it is
    /// sure. For [`Reason::Turned`] the text says what to do in the drawing or with the picks.
    pub(super) fn turned(&mut self, world: &World, name: &str, id: ChainId) -> Option<(Reason, String)> {
        let why = *self.read(world, name)?.turned.get(&id)?;
        let (_, sketch) = crate::sketch::find(world, name)?;
        let reason = if matches!(why, Turned::NotTaken { .. }) { Reason::NotCut } else { Reason::Turned };
        Some((reason, text(&sketch.data, why)))
    }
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
/// its side is the turned one. The way out for a contour that is not cut is in `dxf_answer`.
fn text(data: &SketchData, why: Turned) -> String {
    match why {
        // The drawing does not say which of the two it is. Without one of its edges, a thin ring is cut as a disc.
        Turned::Twice { outer, inner } => format!(
            "two contours lie on each other, so the outline can be drawn twice: {}, and {}. If they are the two edges of a thin part, leave \
             both in the drawing and state their sides: Outside for the outer one and Inside for the inner one, in two operations, or in \
             Per-chain overrides of a Plasma Profile. A Laser Profile has no side to state, so it cannot cut them. If the outline is drawn \
             twice, take one of the two out of the drawing.",
            contour(data, outer),
            contour(data, inner)
        ),
        Turned::NotTaken { outer, more } => {
            let more = match more {
                0 => String::new(),
                1 => " One more contour round it is not cut.".to_owned(),
                n => format!(" {n} more contours round it are not cut."),
            };
            format!("a contour that this operation does not cut stands round it: {}.{more}", contour(data, outer))
        }
        Turned::Whole { outer } => format!(
            "the operation takes the whole drawing, and the outermost contour can be a frame: {}. If it is a frame, take each line \
             of it out of the drawing. Do not pick a frame: it turns the sides round. If it is an outline of the part, pick the layers or the \
             chains to cut, and not the whole drawing.",
            contour(data, outer)
        ),
    }
}

#[cfg(test)]
mod tests {
    use std::collections::hash_map::DefaultHasher;
    use std::hash::Hasher;

    use super::*;
    use crate::commands::{Command, DxfOptions, ImportDxf, SetStock};
    use crate::operation::dxf_outline::stamp_salt;
    use crate::operation::{seed_params, GeoSel, OpType};
    use crate::schema::Location;
    use crate::stock::StockShape;

    /// #10159: an operation that read a side which a contour round its picks can turn round gets the
    /// entry too, so its old program reads Stale. With each contour picked it keeps its stamp.
    #[test]
    fn a_side_that_a_contour_round_the_picks_can_turn_has_the_entry() {
        let world = crate::world::new_world();
        SetStock::new(&world, StockShape::Box { dx: 200.0, dy: 200.0, dz: 10.0 }, Location::default()).expect("stock").apply(&world);
        let ring = |layer: &str, r: f64| format!("0\nCIRCLE\n8\n{layer}\n10\n50\n20\n50\n40\n{r}\n");
        let dxf = format!("0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n{}{}{}0\nENDSEC\n0\nEOF\n",
            ring("frame", 45.0), ring("cut", 30.0), ring("holes", 10.0));
        ImportDxf::from_bytes(&world, None, "ring.dxf", dxf.as_bytes(), &DxfOptions::default()).expect("dxf").apply(&world);
        let layers = |names: &[&str]| {
            SrcRef::Selection(names.iter().map(|n| GeoSel { entity: "ring".into(), feature: FeatureSel::SketchLayer((*n).into()) }).collect())
        };
        for op in [OpType::Contour, OpType::Chamfer2D, OpType::PlasmaProfile, OpType::LaserProfile] {
            let params = seed_params(op.ordinal());
            let salted = |src: &SrcRef| {
                let mut h = DefaultHasher::new();
                stamp_salt(&world, src, &params, &mut h);
                h.finish() != DefaultHasher::new().finish()
            };
            assert!(salted(&layers(&["cut", "holes"])), "the frame is not cut");
            assert!(salted(&layers(&["holes"])), "the outline is not cut");
            assert!(salted(&SrcRef::Entity("ring".into())), "the whole drawing, three deep");
            assert!(!salted(&layers(&["frame"])), "nothing stands round the frame");
            assert!(!salted(&layers(&["frame", "cut", "holes"])), "each contour is stated");
        }
    }
}
