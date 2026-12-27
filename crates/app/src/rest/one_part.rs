//! Does a copy of a pattern folder surely stand on the part of the first place (#9212, #9319)?
//!
//! Two blocks cannot stand in each other. So a shift that is shorter than the uncut block proves one block, as long as nothing cut
//! it before this setup. After an earlier setup it proves nothing: the parts can be narrower. Then the part as the earlier setups left
//! it is laid over itself with the shift, and where it meets itself it is one part. One owner for the two readers: the program
//! ahead (`rest::copies`) and the rapids at a copy (`operation::rapid_copies`).
//!
//! Provenance: our own document model of the pattern folders (#3012).

use std::hash::Hasher;

use flecs_ecs::core::EntityViewGet;
use flecs_ecs::prelude::World;

use super::across::{Chain, Segment, carried_body, chain_of};
use super::ahead::{Ahead, digest_of};
use super::copies::{MOST_MOVES, Placing, V, all_places, moved, places};
use super::stock_state::load_moves;
use crate::stock_sim::carry_overlap::Solid;

pub(crate) enum OnePart {
    /// No earlier setup cut the stock: its uncut shape is the proof, and each reader has it.
    Uncut,
    /// The part as the earlier setups left it; none where it cannot be read.
    Cut(Option<Solid>),
}

impl OnePart {
    /// For a chain with its moves.
    pub(super) fn of_chain(world: &World, chain: &Chain) -> Self {
        if !chain.cut_before() {
            return Self::Uncut;
        }
        let (mut laid, mut work) = (Vec::with_capacity(chain.segments.len()), 0usize);
        for (i, s) in chain.segments.iter().enumerate() {
            let earlier = s.ops.iter().filter(|a| !a.suppressed && i + 1 < chain.segments.len());
            let Some(ops) = earlier.map(|a| at_all_copies(world, a, &mut work)).collect::<Option<Vec<_>>>() else { return Self::Cut(None) };
            laid.push(Segment { setup: s.setup.clone(), turn: s.turn, ops: ops.concat() });
        }
        let chain = &Chain { segments: laid };
        let min_r = chain.ops().map(|a| a.radius).fold(f64::INFINITY, f64::min);
        let body = Some(min_r).filter(|r| r.is_finite()).and_then(|r| carried_body(world, chain, r, false).ok());
        Self::Cut(body.map(|b| Solid::of(&b)))
    }

    /// For the operation `name`; a chain that is refused proves nothing.
    pub(crate) fn of(world: &World, name: &str, setup: Option<&str>) -> Self {
        chain_of(world, name, setup, true).map_or(Self::Cut(None), |chain| Self::of_chain(world, &chain))
    }

    pub(crate) fn is_cut(&self) -> bool {
        matches!(self, Self::Cut(_))
    }

    /// The copy at `c` surely stands on the part of the first place; `uncut` is the proof for a stock that nothing cut before.
    pub(crate) fn holds(&self, c: V, uncut: impl FnOnce() -> bool) -> bool {
        match self {
            Self::Uncut => uncut(),
            Self::Cut(part) => c[2] == 0.0 && part.as_ref().is_some_and(|p| p.meets_itself([c[0], c[1]])),
        }
    }
}

/// `a` at each copy of its folder, on or off: so a copy that goes on or off changes no proof, and the part is never larger than it is.
/// None for an operation that has no moves or no width to read, and for too much work.
fn at_all_copies(world: &World, a: &Ahead, work: &mut usize) -> Option<Vec<Ahead>> {
    let a = as_read(world, a, true);
    let places = all_places(world, &a.name);
    *work = work.saturating_add(a.moves.len().saturating_mul(places.len()));
    if a.moves.is_empty() || a.radius.is_nan() || a.radius <= 0.0 || *work > MOST_MOVES {
        return None;
    }
    places.into_iter().map(|v| moved(&a, v)).collect()
}

/// `a` as the readings at a copy take it. One of a folder with copy 1 off counts for no other reader (#9101), so its path is not in the
/// chain and is put in here. `with_moves`: the moves of such a one too.
fn as_read(world: &World, a: &Ahead, with_moves: bool) -> Ahead {
    let mut a = a.clone();
    if !a.cut {
        a.cut = true;
        a.path = path_of(world, &a.name).0;
        if with_moves {
            load_moves(world, std::slice::from_mut(&mut a));
        }
    }
    a
}

/// The signatures of the path of `name` and of its tool axes.
fn path_of(world: &World, name: &str) -> (u64, u64) {
    let sigs = crate::model::find_by_name(world, name).and_then(|e| e.entity_view(world).try_get::<&crate::schema::Toolpath>(|t| (t.path_sig(), t.pose_sig())));
    sigs.unwrap_or((0, 0))
}

/// For the stamp of a member of a folder, and of an operation beside a block of another folder (#9280): all that the readings at its
/// places take from the program ahead and from the stock. Each
/// operation goes in as [`as_read`] gives it, counted by the other readers or not, with each place of its folder and the ones that are on.
pub(crate) fn write_ahead(world: &World, name: &str, setup: Option<&str>, h: &mut std::hash::DefaultHasher) {
    if crate::operation::write_setup_stock(world, setup, h).is_none() {
        h.write(b"no stock to read");
    }
    let Ok(chain) = chain_of(world, name, setup, false) else { return h.write(b"the program ahead is refused") };
    let placing = Placing::of_each(world, name);
    chain.term(world, h);
    let put = |places: Vec<V>, h: &mut std::hash::DefaultHasher| {
        h.write_usize(places.len());
        places.iter().flatten().for_each(|v| h.write_u64(v.to_bits()));
    };
    for s in &chain.segments {
        for a in s.ops.iter().filter(|a| !a.suppressed) {
            h.write_u64(digest_of(&[as_read(world, a, false)]));
            h.write_u64(path_of(world, &a.name).1);
            // One of the same folder cuts each copy itself.
            h.write_u8(u8::from(placing.with(a)));
            put(all_places(world, &a.name), h);
            put(places(world, &a.name), h);
        }
        h.write_u8(0xfe);
    }
}
