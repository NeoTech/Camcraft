//! What stands of the stock in a setup with "Its own stock" in the same hold
//! (#8770). The rest reads such a setup as uncut, which is the safe side for a
//! path. A probe that states the work offset needs the real height: the part
//! was not moved, so the cuts of the setups before it are in it.
//!
//! [`cuts_behind_a_clip`] says which cuts count, for the stamp and for the
//! height, and the program sim itself cuts them: there is no second walk here.
//! - A suppressed operation is not in the program, so its cut is not there.
//! - A setup on another machine starts on its own block (#404), as the rest
//!   reads it: no cut crosses a machine change.
//!
//! Provenance: our own design; the walk is the one of the program sim.

use std::hash::Hasher;

use flecs_ecs::prelude::World;

use super::{Entry, Segment, all_ahead, carry, passed};
use crate::geometry::transform_point;
use crate::rest::ahead::digest_of;
use crate::stock_sim::route::{blocks_differ, stands_round_a_model};
use crate::operation::OpParams;
use crate::stock_sim::{Columns, Dexel, plan_ops, refuse_unjudged};

/// What the stock of a setup is made of, as the program ahead left it.
struct Behind {
    /// The setups that the stock passes with the cuts of the program in them,
    /// from the block that it is made of, when a cut stands behind a clip, or
    /// when the block there is not the one of the setup that the clip enters
    /// (#8911: the setup of that block can have no operation).
    /// `None` when the rest chain reads the same stock, with its own refusals.
    segments: Option<Vec<Segment>>,
    /// The setups whose block stands round a model that a clip took as what
    /// stands (#8908). It is no part of `segments`, and it is on the machine.
    round: Vec<Option<String>>,
}

/// What [`Behind`] says of the stock that `name` finds in `setup`.
///
/// # Errors
/// A cut that a refused carry takes on its way to the clip.
fn cuts_behind_a_clip(world: &World, name: &str, setup: Option<&str>) -> Result<Behind, String> {
    let in_program = |n: &str| crate::model::find_by_name(world, n).is_some_and(|e| !crate::active_program::is_suppressed(world, &e));
    let consumer = crate::setup::effective(world, setup);
    let ahead = all_ahead(world, name, false).into_iter().filter(|a| a.cut && a.setup != consumer && in_program(&a.name)).collect();
    let mut segments = passed(world, ahead, consumer);
    // While no clip counts, the own block of `start` is what stands.
    let (mut start, mut cut, mut behind_clip, mut refused) = (0, false, false, None);
    let mut round = Vec::new();
    for i in 1..segments.len() {
        let (from, to) = (segments[i - 1].setup.as_deref(), segments[i].setup.as_deref());
        cut |= !segments[i - 1].ops.is_empty();
        let other_machine = || from.zip(to).is_some_and(|(from, to)| carry::one_machine(world, from, to).is_err());
        match carry::entry(world, from, to) {
            Ok(Entry::Clip) if !other_machine() => {
                behind_clip |= cut || blocks_differ(world, segments[start].setup.as_deref(), to);
                if !behind_clip {
                    // The same block, or a model inside it. No cut is before it.
                    if stands_round_a_model(world, segments[start].setup.as_deref(), to) {
                        round.push(segments[start].setup.clone());
                    }
                    start = i;
                }
            }
            Ok(Entry::Carry(turn)) => segments[i].turn = Some(turn),
            Ok(entry) => match taken_along(world, from, to).filter(|_| matches!(entry, Entry::Clip)) {
                // The cuts go with the part to the other machine, by a carry
                // that nothing can judge.
                Some(why) => (behind_clip, refused) = (behind_clip | cut, refused.or(Some(why))),
                None => {
                    (start, cut, behind_clip, refused) = (i, false, false, None);
                    round.clear();
                }
            },
            Err(why) => refused = refused.or(Some(why)),
        }
    }
    match refused {
        Some(why) if behind_clip => Err(why),
        _ => Ok(Behind { segments: behind_clip.then(|| segments.split_off(start)), round }),
    }
}

/// The top of an uncut block.
struct BlockTop {
    z: f64,
    /// A level face is at the top, not only an edge or a point.
    level: bool,
}

/// The highest point of the own block of `from`, in the frame of `setup`;
/// `None` when it has no stock.
fn block_top(world: &World, from: Option<&str>, setup: Option<&str>) -> Result<Option<BlockTop>, String> {
    let to = crate::setup::effective(world, setup);
    let turn = match (from, to.as_deref()) {
        (Some(from), Some(to)) => crate::setup_relative::transform_between(world, from, to)?,
        _ => Default::default(),
    };
    let facets = crate::setup::stock_entity(world, from).and_then(|e| crate::model::world_facets(world, &e));
    let faces: Vec<[f64; 3]> = facets.into_iter().flatten().map(|t| [t.a, t.b, t.c].map(|p| transform_point(p, turn.pos, turn.rot).z)).collect();
    let top = faces.iter().flatten().copied().filter(|z| z.is_finite()).reduce(f64::max);
    Ok(top.map(|z| BlockTop { z, level: faces.iter().any(|f| f.iter().all(|v| z - v <= 1e-6)) }))
}

/// The highest of the blocks `from`, in the frame of `setup`.
fn highest_block<'a>(world: &World, from: impl Iterator<Item = &'a Option<String>>, setup: Option<&str>) -> Result<Option<f64>, String> {
    let mut highest = None;
    for s in from {
        if let Some(BlockTop { z, .. }) = block_top(world, s.as_deref(), setup)? {
            highest = Some(highest.map_or(z, |h: f64| h.max(z)));
        }
    }
    Ok(highest)
}

/// The refusal of the carry that takes the part to the machine of `to`, when a
/// setup between the two takes what the one before it leaves.
fn taken_along(world: &World, from: Option<&str>, to: Option<&str>) -> Option<String> {
    let names = crate::setup::names(world);
    let at = |name: Option<&str>| names.iter().position(|n| Some(n.as_str()) == name);
    let way = names.get(at(from)?..=at(to)?)?;
    let change = way.windows(2).rfind(|w| carry::one_machine(world, &w[0], &w[1]).is_err())?;
    carry::entry(world, Some(&change[0]), Some(&change[1])).err()
}

#[cfg(test)]
thread_local!(static BEFORE_8911: std::cell::Cell<bool> = const { std::cell::Cell::new(false) });

/// `true` in a test only, which makes the stamp of a file from before #8911.
fn law_before_8911() -> bool {
    #[cfg(test)]
    let before = BEFORE_8911.get();
    #[cfg(not(test))]
    let before = false;
    before
}

#[cfg(test)]
thread_local!(static BEFORE_8908: std::cell::Cell<bool> = const { std::cell::Cell::new(false) });

/// `true` in a test only, which makes the stamp of a file from before #8908.
fn law_before_8908() -> bool {
    #[cfg(test)]
    let before = BEFORE_8908.get();
    #[cfg(not(test))]
    let before = false;
    before
}

/// The digest of the program ahead, when a cut ahead stands in the stock of
/// `setup` behind a clip, or when the clearance of the probe can be over higher
/// stock (#8908); `None` when the rest chain reads the same stock.
pub fn clipped_digest(world: &World, name: &str, setup: Option<&str>, params: &OpParams) -> Option<u64> {
    let mut h = std::hash::DefaultHasher::new();
    h.write(b"camcraft-standing-v1");
    let Behind { segments, round } = cuts_behind_a_clip(world, name, setup).unwrap_or_else(|why| {
        h.write(why.as_bytes());
        Behind { segments: Some(Vec::new()), round: Vec::new() }
    });
    // #8908: a path made before it can have its clearance in this stock.
    let rises = !law_before_8908() && clearance_can_rise(world, name, setup, params, segments.as_deref(), &round);
    if segments.is_none() && !rises {
        return None;
    }
    let segments = segments.unwrap_or_default();
    if rises {
        h.write(b"clearance-over-the-stock-beside-the-block-8908");
        for s in &round {
            h.write(s.as_deref().unwrap_or("").as_bytes());
            if crate::operation::write_setup_stock(world, s.as_deref(), &mut h).is_none() {
                h.write_u8(0xfe);
            }
        }
    }
    // #8911: a height made before it started on the block of the first cut.
    if segments.first().is_some_and(|s| s.ops.is_empty()) && !law_before_8911() {
        h.write(b"from-the-block-of-a-setup-with-no-cut-8911");
    }
    for s in segments {
        h.write(format!("{:?}", s.turn).as_bytes());
        h.write_u64(digest_of(&s.ops));
        h.write(s.setup.as_deref().unwrap_or("").as_bytes());
        if crate::operation::write_setup_stock(world, s.setup.as_deref(), &mut h).is_none() {
            h.write_u8(0xfe);
        }
    }
    Some(h.finish())
}

/// The grid of a tilted stock can read this much over the uncut block, mm.
const GRID_OVER_THE_BLOCK: f64 = 1.0;

/// Whether the probe can have another clearance than it had before #8908, read with
/// no simulation: an uncut block on the way is not under that clearance. On a
/// carried stock with a cut in it, only the clearance of the user is known here.
fn clearance_can_rise(world: &World, name: &str, setup: Option<&str>, params: &OpParams, segments: Option<&[Segment]>, round: &[Option<String>]) -> bool {
    use crate::commands::setup_probe::{OVER_STOCK, user_clearance};
    // A carry that refuses gives no path, before #8908 and now.
    let Ok(incoming) = super::carried_stock_block(world, name, setup) else { return false };
    let origin = incoming.map(|(origin, _)| Some(origin)).filter(|_| segments.is_some() || super::cuts_ahead(world, name, setup));
    let mut before = user_clearance(world, name, setup, params).unwrap_or(f64::NEG_INFINITY);
    if origin.is_none() {
        let own = crate::setup_stock::effective_stock_aabb(world, setup).map(|b| b.max.z);
        before = before.max(own.map_or(f64::NEG_INFINITY, |own| own + OVER_STOCK));
    }
    let blocks = segments.unwrap_or_default().iter().map(|s| &s.setup).chain(round).chain(&origin);
    match highest_block(world, blocks, setup) {
        Ok(high) => high.is_some_and(|high| before <= high + GRID_OVER_THE_BLOCK),
        Err(_) => true,
    }
}

/// The stock that a setup is entered with, for its setup probe.
pub struct Standing {
    /// The stock of the program sim, where a cut or another block stands behind
    /// a clip; `None` when the rest chain reads the same stock.
    pub grid: Option<Dexel>,
    /// The setups whose blocks the grid is made of.
    blocks: Vec<Option<String>>,
    /// The highest block that stands round a model and is not in the grid
    /// (#8908). It is uncut here, which is the safe side for a clearance.
    pub round_top: Option<f64>,
}

/// A grid reads its tops at the middle of each column, so it can read a ridge too
/// low. Within this many cells the ridge of the uncut block is taken.
const RIDGE_CELLS: f64 = 4.0;

impl Standing {
    /// The highest stock beside the point that the probe touches: `grid`, which is
    /// this one or the one of the stock from `origin`, and the block round a model.
    ///
    /// # Errors
    /// A turn between two setups that can not be read.
    pub fn highest(&self, world: &World, setup: Option<&str>, grid: Option<(&Dexel, Option<&str>)>) -> Result<Option<f64>, String> {
        let Some((grid, origin)) = grid else { return Ok(self.round_top) };
        let cols = Columns::of_grid(grid);
        let tops = (0..cols.ny()).flat_map(|iy| (0..cols.nx()).map(move |ix| (ix, iy))).map(|(ix, iy)| cols.top_at(ix, iy));
        let mut top = tops.filter(|z| z.is_finite()).fold(f64::NEG_INFINITY, f64::max);
        let origin = [origin.map(str::to_owned)];
        let blocks = if self.grid.is_some() { &self.blocks[..] } else { &origin[..] };
        for from in blocks {
            if let Some(block) = block_top(world, from.as_deref(), setup)?.filter(|b| !b.level && b.z - top <= RIDGE_CELLS * cols.cell()) {
                top = top.max(block.z);
            }
        }
        Ok(Some(self.round_top.map_or(top, |round| round.max(top))))
    }
}

/// What stands in `setup` before `name`. The walk starts on the block of the
/// first segment, also when that setup cuts nothing.
///
/// # Errors
/// Each refusal of the program sim.
pub fn standing_stock(world: &World, name: &str, setup: Option<&str>) -> Result<Standing, String> {
    let Behind { segments, round } = cuts_behind_a_clip(world, name, setup)?;
    let round_top = highest_block(world, round.iter(), setup)?;
    let blocks = segments.iter().flatten().map(|s| s.setup.clone()).collect();
    let grid = segments.map(|segments| simulated(world, segments)).transpose()?;
    Ok(Standing { grid, blocks, round_top })
}

/// The stock that the program sim enters the last of `segments` with.
fn simulated(world: &World, segments: Vec<Segment>) -> Result<Dexel, String> {
    let into = segments.last().and_then(|s| s.setup.clone()).ok_or("no setup")?;
    let ops: Vec<_> = segments.iter().flat_map(|s| &s.ops).filter_map(|a| crate::model::find_by_name(world, &a.name).map(|e| (a.name.clone(), e))).collect();
    let planned = plan_ops(world, &ops)?;
    if planned.is_empty() && !ops.is_empty() {
        return Err("the simulation cuts no operation before this setup".into());
    }
    refuse_unjudged(&planned)?;
    let first = planned.first().map(|p| crate::setup::effective(world, p.setup.as_deref()));
    let end = first.and_then(|first| segments.iter().position(|s| s.setup == first)).map_or(segments.len(), |i| i + 1);
    let lead = segments.into_iter().take(end).map(|s| s.setup).collect();
    carry::walk(world, &planned, lead, Some(&into), false)?.held.into_tops()
}

#[cfg(test)]
#[path = "standing_tests.rs"]
mod tests;
