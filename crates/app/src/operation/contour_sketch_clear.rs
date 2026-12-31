//! #10214: the other closed contours of a drawing, which the cut of a closed
//! chain stays clear of, picked or not. An outline with a gap, a branch or a
//! crossing counts too (#10249); an open line that is no outline does not.
//!
//! A contour that is not picked says that something stays there, as much as a
//! picked one does. One contour is no wall: a ring that is cut Inside stands in
//! waste when the ring round it is cut Inside too (a counterbore).
//! Provenance: our own design (docs/decisions/10214-entry-clear-of-islands.md,
//! 10249-broken-island-outline.md) over `geometry::sketch_chains`; no vendor material consulted.

use std::collections::{BTreeSet, HashMap};
use std::hash::Hasher;

use flecs_ecs::prelude::World;

use crate::geo2d::{Loop, Point2, Region, overlap::bounds};
use crate::geometry::sketch_chains::{ChainId, LoopRole};
use crate::machining2d::{GenError, KeepClear, KeepWall, Side};
use crate::sketch_data::SketchData;

use super::contour_sketch::ResolvedSketchChain;
use super::contour_sketch_pick::{transform_chain_pts, visit_src_chains};
use super::wcs_yaw::Rot2;
use super::{ChainSide, FeatureSel, GeoSel, OpParams, SrcRef};

/// A contour of a source drawing that the operation does not pick.
#[derive(Clone, Debug)]
pub(super) struct Unpicked {
    entity: String,
    label: String,
    /// The one closed walk, or the lines of a broken outline.
    lines: Vec<Vec<Point2>>,
    broken: bool,
    error: f64,
}

impl Unpicked {
    fn wall(&self) -> KeepWall {
        if self.broken {
            return KeepWall::broken(self.label.clone(), self.lines.clone(), self.error);
        }
        KeepWall::closed(format!("{} (a contour of the drawing that is not picked)", self.label), self.lines.concat(), self.error)
    }
}

/// The closed contours and the broken outlines of the drawings of `items` that `items` does not have.
pub(super) fn unpicked(world: &World, items: &[ResolvedSketchChain], tolerance: f64) -> Result<Vec<Unpicked>, GenError> {
    let mut out = Vec::new();
    let drawings: BTreeSet<&str> = items.iter().filter(|i| i.closed).map(|i| i.entity.as_str()).collect();
    for name in drawings {
        let Some((entity, sketch)) = crate::sketch::find(world, name) else { continue };
        let Some(pose) = crate::sketch::world_pose(world, &entity) else { continue };
        let picked: BTreeSet<ChainId> = items.iter().filter(|i| i.entity == name).map(|i| i.chain_id).collect();
        for chain in sketch.data.chains().all().filter(|c| c.is_closed() && !picked.contains(&c.id())) {
            let pts = transform_chain_pts(pose, &chain.sample(tolerance))?;
            if pts.len() < 3 {
                continue;
            }
            let feature = FeatureSel::SketchChain(chain.id());
            let label = crate::pick::geo_label(world, &GeoSel { entity: name.to_owned(), feature });
            out.push(Unpicked { entity: name.to_owned(), label, lines: vec![pts], broken: false, error: chain.chord_error(tolerance) });
        }
        let outlines = sketch.data.broken_outlines()
            .map_err(|e| GenError::Invalid(format!("DXF profile '{name}' cannot be checked for broken outlines: {e}")))?;
        for outline in outlines {
            // A run that is picked by itself is cut on its line, so it is no wall.
            let lines = outline.lines(tolerance, |id| picked.contains(&id));
            let lines = lines.iter().map(|l| transform_chain_pts(pose, l)).collect::<Result<Vec<_>, _>>()?;
            if !lines.is_empty() {
                let label = super::dxf_outline::broken_label(&sketch.data, name, outline);
                out.push(Unpicked { entity: name.to_owned(), label, lines, broken: true, error: outline.chord_error(tolerance) });
            }
        }
    }
    Ok(out)
}

pub(super) fn rotate(all: &mut [Unpicked], rot: &Rot2) {
    for p in all.iter_mut().flat_map(|u| &mut u.lines).flatten() {
        *p = rot.p2(*p);
    }
}

/// The walls of one drawing: `outside` for a chain that is cut Outside, and
/// `inside` for one that is cut Inside.
#[derive(Default)]
struct Drawing {
    outside: Vec<KeepWall>,
    inside: Vec<KeepWall>,
    /// The place of each picked chain in `outside`.
    own: HashMap<ChainId, usize>,
}

/// The walls that each closed chain of one operation keeps clear of.
#[derive(Default)]
pub(super) struct Walls {
    drawings: HashMap<String, Drawing>,
}

impl Walls {
    /// The walls of the chains that are cut one by one.
    pub(super) fn each(items: &[ResolvedSketchChain], others: &[Unpicked]) -> Self {
        let mut walls = Self::group(others);
        for item in items.iter().filter(|i| i.closed) {
            let drawing = walls.drawings.entry(item.entity.clone()).or_default();
            let wall = KeepWall::closed(item.label.clone(), item.pts.clone(), item.sample_error);
            if item.eff_side != Some(Side::Inside) {
                drawing.inside.push(wall.clone());
            }
            drawing.own.insert(item.chain_id, drawing.outside.len());
            drawing.outside.push(wall);
        }
        walls
    }

    /// The walls of the chains that are cut as one region: each picked wall is
    /// in the region.
    pub(super) fn group(others: &[Unpicked]) -> Self {
        let mut walls = Self::default();
        for u in others {
            let drawing = walls.drawings.entry(u.entity.clone()).or_default();
            let wall = u.wall();
            drawing.inside.push(wall.clone());
            drawing.outside.push(wall);
        }
        walls
    }

    /// What the cut of `item` on `side` keeps clear of.
    pub(super) fn of(&self, item: &ResolvedSketchChain, side: Side) -> KeepClear<'_> {
        match self.drawings.get(&item.entity) {
            Some(d) if side == Side::Inside => KeepClear { walls: &d.inside, own: None },
            Some(d) => KeepClear { walls: &d.outside, own: d.own.get(&item.chain_id).copied() },
            None => KeepClear::default(),
        }
    }
}

/// The closed chains of one drawing: the parent of each, `None` for one whose
/// place in the nesting is not known.
type Parents = HashMap<ChainId, Option<Option<ChainId>>>;

/// Is `chain` in `round`, at any depth? `None`: the nesting does not know.
fn stands_in(parents: &Parents, chain: ChainId, round: ChainId) -> Option<bool> {
    let mut at = chain;
    for _ in 0..=parents.len() {
        match (*parents.get(&at)?)? {
            Some(up) if up == round => return Some(true),
            Some(up) => at = up,
            None => return Some(false),
        }
    }
    None
}

/// A path saved before #10214 can go through a contour that stays, so a contour
/// that has such a neighbour reads Stale one time. A plate and its holes have
/// none: their stamps stay. (The stamp reads the whole drawing of each pick
/// already, so an edit of a contour that is not picked moves it.) The same holds
/// for a broken outline (#10249), with a salt of its own.
pub(super) fn stamp(world: &World, src: &SrcRef, params: &OpParams, hash: &mut std::hash::DefaultHasher) {
    let OpParams::Contour { side, chain_overrides, .. } = params else { return };
    let mut cuts: Vec<(String, ChainId, Side)> = Vec::new();
    let mut runs: BTreeSet<ChainId> = BTreeSet::new();
    let _ = visit_src_chains(world, src, |entity, _, chain, _| {
        if !chain.is_closed() {
            runs.insert(chain.id());
            return Ok(());
        }
        let row = chain_overrides.iter().find(|o| o.entity == entity && o.chain == chain.id()).and_then(|o| o.side);
        let natural = || match chain.nesting() {
            Some(Ok(n)) if n.role == LoopRole::Hole => Side::Inside,
            _ => Side::Outside,
        };
        let way = match (row, *side) {
            (Some(ChainSide::Inside), _) => Side::Inside,
            (Some(ChainSide::Outside), _) => Side::Outside,
            (_, Side::Auto) => natural(),
            (_, side) => side,
        };
        cuts.push((entity.to_owned(), chain.id(), way));
        Ok(())
    });
    let drawings: BTreeSet<&String> = cuts.iter().map(|(entity, ..)| entity).collect();
    let (mut closed, mut broken) = (false, false);
    for name in drawings {
        let Some((_, sketch)) = crate::sketch::find(world, name) else { continue };
        let parents: Parents = sketch.data.chains().all().filter(|c| c.is_closed())
            .map(|c| (c.id(), c.nesting().and_then(|n| n.as_ref().ok()).map(|n| n.parent))).collect();
        let cut: HashMap<ChainId, Side> = cuts.iter().filter(|(entity, ..)| entity == name).map(|(_, id, way)| (*id, *way)).collect();
        broken = broken || broken_beside(&sketch.data, &cut, &runs);
        closed = closed || cut.iter().any(|(&id, &way)| parents.keys().filter(|&&other| other != id).any(|&other| {
            let within = stands_in(&parents, other, id);
            if way == Side::Inside {
                within != Some(false) && cut.get(&other) != Some(&Side::Inside)
            } else {
                within != Some(true)
            }
        }));
    }
    if closed {
        // The second word: a plunge in the middle of a large island is refused too.
        hash.write(b"closed-chain-clear-10214-10249");
    }
    if broken {
        hash.write(b"broken-outline-clear-10249");
    }
}

/// Does a line of a broken outline of `data` stand in the air of one of the closed chains of `cut`?
/// `runs` are the open chains that are picked by themselves.
fn broken_beside(data: &SketchData, cut: &HashMap<ChainId, Side>, runs: &BTreeSet<ChainId>) -> bool {
    /// The chords of the read, and what counts as the cut's own wall drawn again (mm).
    const READ: f64 = 0.05;
    let Ok(outlines) = data.broken_outlines() else { return true };
    if outlines.is_empty() {
        return false;
    }
    let lines: Vec<Vec<Point2>> = outlines.iter().flat_map(|o| o.lines(READ, |id| runs.contains(&id))).collect();
    let boxes: Vec<_> = lines.iter().map(|l| bounds(l)).collect();
    cut.iter().any(|(id, &way)| {
        let Some(chain) = data.chains().find(*id) else { return false };
        let pts = chain.sample(READ);
        let (lo, hi) = bounds(&pts);
        let apart = |(a, b): &(Point2, Point2)| b.x < lo.x || a.x > hi.x || b.y < lo.y || a.y > hi.y;
        let inside = way == Side::Inside;
        if !inside && boxes.iter().any(apart) {
            return true;
        }
        // Only a chain with a line at it needs its region.
        let near: Vec<_> = lines.iter().zip(&boxes).filter(|(_, b)| !apart(b)).map(|(l, _)| l).collect();
        !near.is_empty() && Loop::new(pts).and_then(|l| Region::new(vec![l]))
            .and_then(|r| r.offset(if inside { -READ } else { READ }))
            .is_ok_and(|r| near.iter().any(|l| r.clip_polyline(l, inside).is_ok_and(|kept| !kept.is_empty())))
    })
}
