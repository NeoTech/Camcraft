//! The program as it posts, for a law that reads each move of it (#10170): the sections in their
//! order, each with the path that the post writes (`pattern::plan` and `pattern::path_for`, as
//! `streams` calls them), and the moves that are in no path. The post script writes those: the way
//! from the end of a section to the start of the next one, and the lift after the last cut.
//!
//! ## The moves beside the paths
//!
//! - **The lift** at the end of a section goes straight up, for a tool change, a stop, a trip home or
//!   the program end, or to the next clearance height.
//! - **The way in**: down over the end of the section before to the clearance height (with the new
//!   tool, if it changed), across at that height, or at the first point if that is higher, and down.
//!   A post that goes across at the top of its travel comes down over the first point only.
//! - **From an unknown place** ([`Start::Unknown`]) only the way down over the first point is known.
//! - X and Y go home, and to a stated place for a tool change, at the top of the travel only.
//!
//! Provenance: our own reading of our own posts (`xyFirst` in `assets/posts`); no vendor material.

use std::collections::HashMap;

use flecs_ecs::prelude::{Entity, World};

use super::{pattern, setup_change, wcs_context};
use crate::cl::{Move, MoveKind, Toolpath as ClPath, is_vertical};
use crate::geometry::Point3;
use crate::machine::Kind;
use crate::post::AfterOperation;
use crate::schema::{BetweenSetups, Operation};
use crate::{model, operation, part_in_spindle, program_entry, setup, setup_mount, setup_post_options};

/// The script that writes the program for the setup that an operation declares.
pub(crate) type ScriptOf<'a> = dyn Fn(Option<&str>) -> Option<String> + 'a;

/// Where the tool stands before the first move of a section.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Start {
    /// Over the end of the section before, where that one ended.
    At(Point3),
    /// The document does not say: the first section of a file, one after a trip home or in another
    /// work offset, and each section of a machine that does not go across over the work (a lathe).
    Unknown,
}

/// One section of the program.
pub(crate) struct Section {
    pub name: String,
    pub entity: Entity,
    pub op: Operation,
    /// The setup that it runs in.
    pub here: Option<String>,
    /// The path with each copy that the section cuts. Err: the post refuses it too.
    pub path: Result<ClPath, String>,
    pub offsets: Vec<[f64; 3]>,
    /// The clearance height, which the post goes across at. NaN when it cannot be read.
    pub clearance: f64,
    pub start: Start,
    /// The post goes across at the top of the travel, not at the clearance height.
    pub at_top: bool,
    /// The work or the head turns on the way in or out, so no straight line gives that way.
    pub turned: bool,
    /// The machine goes from cut to cut over the work.
    over: bool,
}

/// Which file of the post a section goes to.
type File = (Option<usize>, Option<String>);

/// The sections of the program, in the order in which they post through the mounted posts, or
/// through `script`. A folder that the post refuses leaves its members at their own place: the
/// pattern clause of the gate says why.
pub(crate) fn sections(world: &World, ops: &[(String, Entity)], script: Option<&ScriptOf<'_>>) -> Vec<Section> {
    let alone = || ops.iter().map(|(name, entity)| pattern::Unit { name: name.clone(), entity: *entity, offsets: Vec::new(), last: true }).collect();
    let units = pattern::plan(world, ops).unwrap_or_else(|_| alone());
    let afters = afters(world, ops);
    let options = setup_post_options::in_force(world);
    let mounts = setup_mount::program_mounts(world, script.is_none());
    let file = |here: &Option<String>| -> File {
        let mount = mounts.iter().position(|m| m.setups.contains(&here.clone().unwrap_or_default()));
        (mount, here.clone().filter(|_| options.between_setups == BetweenSetups::FilePerSetup))
    };
    let mut kinds: HashMap<Option<String>, (bool, bool)> = HashMap::new();
    let mut out: Vec<Section> = Vec::with_capacity(units.len());
    let mut after = AfterOperation::None;
    for unit in units {
        let (Some(op), Some(cache)) = (model::operation_of(world, &unit.entity), model::toolpath_of(world, &unit.entity)) else {
            continue; // the post refuses a lost operation by name
        };
        let here = setup::effective(world, op.setup.as_deref());
        let (at_top, over) = *kinds.entry(here.clone()).or_insert_with(|| {
            let text = script.and_then(|s| s(op.setup.as_deref()));
            (operation::crosses_at_top(world, op.setup.as_deref(), text.as_deref()), goes_over(part_in_spindle::work_kind(world, op.setup.as_deref())))
        });
        let clearance = operation::resolve_params(world, op.setup.as_deref(), Some(&op.src), &op.params).map_or(f64::NAN, |h| h.clearance);
        let path = pattern::path_for(&unit, &cache.path, clearance).map(std::borrow::Cow::into_owned);
        let last = out.last().filter(|last| !options.per_op && file(&last.here) == file(&here));
        let start = match last {
            Some(last) if over && after != AfterOperation::GoHome && same_place(world, last, &op) => end_of(last).map_or(Start::Unknown, Start::At),
            _ => Start::Unknown,
        };
        let tilted = |path: &Result<ClPath, String>, of: fn(&[Move]) -> Option<&Move>| path.as_ref().is_ok_and(|p| of(&p.moves).is_some_and(|m| !upright(m)));
        let turned = tilted(&path, <[Move]>::first) || tilted(&path, <[Move]>::last) || last.is_some_and(|l| tilted(&l.path, <[Move]>::last));
        after = if unit.last { afters.get(&unit.name).copied().unwrap_or_default() } else { AfterOperation::None };
        out.push(Section { name: unit.name, entity: unit.entity, op, here, path, offsets: unit.offsets, clearance, start, at_top, turned, over });
    }
    out
}

/// Does a machine of this kind go from cut to cut over the work, with its tool upright?
fn goes_over(kind: Kind) -> bool {
    match kind {
        Kind::Mill | Kind::Plasma | Kind::Waterjet | Kind::Laser | Kind::SinkerEdm => true,
        Kind::Lathe | Kind::MillTurn | Kind::WireEdm => false,
    }
}

fn upright(m: &Move) -> bool {
    m.rotary.is_none() && m.axis.is_none_or(|a| is_vertical(&a))
}

fn end_of(section: &Section) -> Option<Point3> {
    section.path.as_ref().ok()?.end()
}

/// Do the two sections stand in one work offset, with the part held the same way?
fn same_place(world: &World, last: &Section, op: &Operation) -> bool {
    let (a, b) = (last.op.setup.as_deref(), op.setup.as_deref());
    last.here == setup::effective(world, b) || (wcs_context(world, a) == wcs_context(world, b) && super::part_turn(world, a) == super::part_turn(world, b))
}

/// What the program does after each operation. The post refuses a program where this cannot be read.
fn afters(world: &World, ops: &[(String, Entity)]) -> HashMap<String, AfterOperation> {
    let skips = |e: &Entity| model::operation_of(world, e).is_some_and(|op| setup_post_options::of(world, op.setup.as_deref()).skip_stops);
    let read = program_entry::posted_afters(world, ops, skips).and_then(|mut a| setup_change::fold(world, ops, &mut a, true).map(|_| a));
    read.unwrap_or_default()
}

/// The rapids through these points, or nothing.
fn rapids(points: &[Point3]) -> ClPath {
    let moves = points.windows(2).filter(|p| p[0] != p[1]).map(|p| Move::new(MoveKind::Rapid, p[0], p[1], None)).collect();
    ClPath { moves, ..ClPath::default() }
}

impl Section {
    /// The moves beside the path, for steel that ends at Z `top`: the way in and the lift. Over that
    /// height the tool meets nothing of the steel. None of them for a path that turns the work or
    /// the head ([`Section::turned`]), nor on a machine that does not go over the work.
    pub(crate) fn beside(&self, top: f64) -> Vec<ClPath> {
        let Ok(path) = &self.path else { return Vec::new() };
        let (Some(first), Some(end)) = (path.moves.first(), path.end()) else { return Vec::new() };
        if self.turned || !self.over {
            return Vec::new();
        }
        let to = if first.kind == MoveKind::Rapid { first.to } else { first.from };
        let across = self.clearance.max(to.z);
        let high = (top + 1.0).max(across);
        let over = |p: Point3, z: f64| Point3::new(p.x, p.y, z);
        let way = match self.start {
            _ if self.at_top => vec![over(to, high), to],
            Start::At(a) => vec![over(a, high), over(a, across), over(to, across), to],
            Start::Unknown => vec![over(to, across), to],
        };
        [rapids(&way), rapids(&[end, over(end, high.max(end.z))])].into_iter().filter(|p| !p.moves.is_empty()).collect()
    }

    /// Does the section go across from a place that the document does not state, under `top`?
    pub(crate) fn comes_from_nowhere(&self, top: f64) -> bool {
        self.start == Start::Unknown && !self.at_top && (top > self.clearance || self.clearance.is_nan())
    }
}
