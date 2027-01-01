//! The program as the document states it (#10170): the sections in their order, each with its path and
//! the copies of it (`pattern::plan` and `pattern::path_for`, as `streams` calls them), and the place
//! that the tool comes from.
//!
//! This is no reading of the program that is written: a post can write a stop, a turn of the axes or a
//! trip home that no setting names. So nothing here can say that a fixture is clear.
//!
//! Provenance: our own reading of our own document and posts; no vendor material.

use std::collections::HashMap;

use flecs_ecs::prelude::{Entity, World};

use super::{pattern, setup_change, wcs_context};
use crate::cl::{Move, Toolpath as ClPath, is_vertical};
use crate::geometry::Point3;
use crate::post::AfterOperation;
use crate::schema::{BetweenSetups, Operation};
use crate::{model, operation, program_entry, setup, setup_mount, setup_post_options};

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
    /// The program stopped there, or nobody can read what it did: the operator had the machine, so the
    /// axes and the tool can be at each place and at each height.
    AfterStop,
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
    /// The section before has another tool. The change can leave X and Y at another place.
    pub new_tool: bool,
    /// The post is one that goes across at its safe height, not at the clearance height. That height can be
    /// under the top of the travel, so this acquits nothing. It is a part of the mark of a fixture that cannot be read.
    pub at_top: bool,
    /// The work or the head turns on the way in or out, so no straight line gives that way.
    pub turned: bool,
    /// The machine goes from cut to cut over the work (`operation::goes_over`).
    pub over: bool,
}

impl Section {
    /// The lowest height at which a post goes across into this section. NaN when nobody can say.
    fn low(&self) -> f64 {
        let last = match self.start {
            Start::At(a) => a.z,
            Start::Unknown => f64::NAN,
            // Nobody says where the operator left Z.
            Start::AfterStop => return f64::NAN,
        };
        if self.clearance.is_nan() { f64::NAN } else { self.clearance.min(last) }
    }

    /// Does the section go across from a place that the document does not state, under `top`?
    pub(crate) fn comes_from_nowhere(&self, top: f64) -> bool {
        let low = self.low();
        (!matches!(self.start, Start::At(_)) || self.new_tool) && (top > low || low.is_nan())
    }

    /// Does the tool stand upright over the work in each move, also in those between the cuts? A machine
    /// that is named and that nobody could read says nothing about a rotary.
    pub(crate) fn stands_upright(&self, world: &World) -> bool {
        let setup = self.op.setup.as_deref();
        let (path, machine) = setup_mount::machine_of(world, setup);
        let no_rotary = (machine.is_some() || path.is_empty()) && !setup_mount::has_rotary(world, setup);
        self.over && no_rotary && self.path.as_ref().is_ok_and(|p| p.moves.iter().all(upright))
    }
}

/// Which file of the post a section goes to.
type File = (Option<usize>, Option<String>);

/// The sections of the program, in the order in which they post through the mounted posts, or
/// through `script`. A folder that the post refuses leaves its members at their own place: the
/// pattern clause of the gate says why.
pub(crate) fn sections(world: &World, ops: &[(String, Entity)], script: Option<&ScriptOf<'_>>) -> Vec<Section> {
    let alone = || ops.iter().map(|(name, entity)| pattern::Unit { name: name.clone(), entity: *entity, offsets: Vec::new(), last: true }).collect();
    let units = pattern::plan(world, ops).unwrap_or_else(|_| alone());
    let afters = afters(world, ops, script.is_none());
    let options = setup_post_options::in_force(world);
    let mounts = setup_mount::program_mounts(world, script.is_none());
    let file = |here: &Option<String>| -> File {
        let mount = mounts.iter().position(|m| m.setups.contains(&here.clone().unwrap_or_default()));
        (mount, here.clone().filter(|_| options.between_setups == BetweenSetups::FilePerSetup))
    };
    let mut tops: HashMap<Option<String>, bool> = HashMap::new();
    let mut out: Vec<Section> = Vec::with_capacity(units.len());
    // What the program does after each section of `out`. None: nobody can read it.
    let mut done: Vec<Option<AfterOperation>> = Vec::with_capacity(units.len());
    for unit in units {
        let (Some(op), Some(cache)) = (model::operation_of(world, &unit.entity), model::toolpath_of(world, &unit.entity)) else {
            continue; // the post refuses a lost operation by name
        };
        let here = setup::effective(world, op.setup.as_deref());
        let at_top = *tops.entry(here.clone()).or_insert_with(|| {
            let text = script.and_then(|s| s(op.setup.as_deref()));
            operation::crosses_at_top(world, op.setup.as_deref(), text.as_deref())
        });
        let over = operation::goes_over(world, &op, &cache.path);
        let clearance = operation::resolve_params(world, op.setup.as_deref(), Some(&op.src), &op.params).map_or(f64::NAN, |h| h.clearance);
        let path = pattern::path_for(&unit, &cache.path, clearance).map(std::borrow::Cow::into_owned);
        // The last section in the same file: a file of another mount can come between the two.
        let before = (!options.per_op).then(|| out.iter().rposition(|last| file(&last.here) == file(&here))).flatten();
        let last = before.and_then(|i| out.get(i));
        let start = match (last, before.and_then(|i| done.get(i).copied())) {
            (Some(last), Some(after)) => start_after(world, last, after, &op, over),
            _ => Start::Unknown,
        };
        let new_tool = matches!(start, Start::At(_)) && last.is_some_and(|l| l.op.tool != op.tool);
        let tilted = |path: &Result<ClPath, String>, of: fn(&[Move]) -> Option<&Move>| path.as_ref().is_ok_and(|p| of(&p.moves).is_some_and(|m| !upright(m)));
        let turned = tilted(&path, <[Move]>::first) || tilted(&path, <[Move]>::last) || last.is_some_and(|l| tilted(&l.path, <[Move]>::last));
        done.push(match &afters {
            Some(afters) if unit.last => Some(afters.get(&unit.name).copied().unwrap_or_default()),
            Some(_) => Some(AfterOperation::None),
            None => None,
        });
        out.push(Section { name: unit.name, entity: unit.entity, op, here, path, offsets: unit.offsets, clearance, start, new_tool, at_top, turned, over });
    }
    out
}

/// Where a section starts that follows `last` in one file, after what the program did there.
fn start_after(world: &World, last: &Section, after: Option<AfterOperation>, op: &Operation, over: bool) -> Start {
    match after {
        None | Some(AfterOperation::OptionalStop | AfterOperation::ProgramStop) => Start::AfterStop,
        Some(AfterOperation::None) if over && last.over && same_place(world, last, op) => end_of(last).map_or(Start::Unknown, Start::At),
        Some(AfterOperation::None | AfterOperation::GoHome) => Start::Unknown,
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

/// What the program does after each operation. None: it cannot be read, and the post refuses it. `by_post`
/// groups the files as [`sections`] does.
fn afters(world: &World, ops: &[(String, Entity)], by_post: bool) -> Option<HashMap<String, AfterOperation>> {
    let skips = |e: &Entity| model::operation_of(world, e).is_some_and(|op| setup_post_options::of(world, op.setup.as_deref()).skip_stops);
    program_entry::posted_afters(world, ops, skips).and_then(|mut a| setup_change::fold(world, ops, &mut a, by_post).map(|_| a)).ok()
}
