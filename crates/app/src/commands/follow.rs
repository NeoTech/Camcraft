//! What a command changes beside an operation (its tool, its material, its setup) changes
//! the numbers that are made for it. The history runs every command, so this one place
//! sees each door: an edit of the tool, another material, a move to another setup, "Use
//! suggestion" on another operation.
//!
//! No number of an operation goes up here, whoever gave it (`operation::landing::follow`).
//! What the command itself states of the operation stands as stated.
//!
//! Another machine changes no number and stales no path (#1241): the post names what
//! is over its limits, and Generate takes the numbers that stand.
//!
//! Where a number moves, the stamp drops: the operation reads out of date, as
//! after an edit. It is one undo step with the command.
//!
//! Provenance: our own command law.

use std::collections::BTreeMap;
use std::rc::Rc;

use flecs_ecs::prelude::World;

use super::Command;
use crate::machine::Kind;
use crate::model;
use crate::operation::feed_hold::FeedHold;
use crate::operation::numbers::{self, Cut, Inputs};
use crate::schema::Operation;
use crate::tools::{Tool, WorkMaterial};

/// An operation, and what its numbers are made for.
struct Stand {
    op: Operation,
    tool: Rc<Tool>,
    beside: Beside,
}

/// What a setup gives to its operations.
#[derive(Clone, Copy)]
struct Beside {
    material: Option<WorkMaterial>,
    document: Option<WorkMaterial>,
    hold: FeedHold,
    /// `None`: a part in the spindle, which takes each kind.
    machine: Option<Kind>,
}

impl Beside {
    fn of(world: &World, setup: Option<&str>, document: Option<WorkMaterial>) -> Self {
        Self {
            material: crate::stock_material::in_force(world, setup),
            document,
            hold: FeedHold::of(world, setup),
            machine: (!crate::part_in_spindle::active(world, setup)).then(|| crate::machine::kind_of_setup(world, setup)),
        }
    }
}

impl Stand {
    fn cut(&self) -> Cut<'_> {
        let Beside { material, document, hold, machine } = self.beside;
        // The limits of a machine that does not run the operation say nothing of it.
        let runs = machine.is_none_or(|kind| self.op.params.kind().info().admits(kind));
        Cut { name: &self.op.tool, tool: &self.tool, material, document, hold: if runs { hold } else { FeedHold::default() } }
    }
}

/// Runs before and after each command: one pass over the names, and one reading
/// of each tool and of each setup.
fn stands(world: &World) -> BTreeMap<String, Stand> {
    let named = model::named_entities(world);
    let marked: Vec<(&String, Operation)> = named.iter().filter_map(|(name, e)| Some((name, model::operation_of(world, e)?))).collect();
    let mut tools: BTreeMap<&str, Rc<Tool>> = BTreeMap::new();
    let mut setups: BTreeMap<Option<String>, Beside> = BTreeMap::new();
    if !marked.is_empty() {
        tools.extend(named.iter().filter_map(|(name, e)| Some((name.as_str(), Rc::new(model::tool_of(world, e)?)))));
    }
    let document = crate::cutting::material_of(world);
    marked
        .into_iter()
        .filter_map(|(name, op)| {
            let tool = Rc::clone(tools.get(op.tool.as_str())?);
            let beside = *setups.entry(op.setup.clone()).or_insert_with(|| Beside::of(world, op.setup.as_deref(), document));
            Some((name.clone(), Stand { op, tool, beside }))
        })
        .collect()
}

/// `now` with its numbers for what stands beside it now; `None` where nothing moves.
fn followed(was: &Stand, now: &Stand) -> Option<Operation> {
    let (from, to) = (was.cut(), now.cut());
    // Another tool is a change of the operation: its own door made it.
    if was.op.tool != now.op.tool || Inputs::of(&from) == Inputs::of(&to) {
        return None;
    }
    let changed = numbers::follow(&was.op, &now.op, &from, &to, true, &[]);
    let moves = changed.params != now.op.params || changed.spindle_rpm != now.op.spindle_rpm;
    moves.then(|| Operation { params: changed.params, spindle_rpm: changed.spindle_rpm, origins: changed.origins, stamp: None, ..now.op.clone() })
}

/// A command with the operations that followed it.
struct WithFollowers {
    command: Box<dyn Command>,
    /// The name, before, after.
    operations: Vec<(String, Operation, Operation)>,
}

/// Apply `command`; what is returned undoes and redoes it with the operations
/// that followed.
pub(super) fn apply(world: &World, command: impl Command + 'static) -> Box<dyn Command> {
    let before = stands(world);
    command.apply(world);
    let command: Box<dyn Command> = Box::new(command);
    if before.is_empty() {
        return command;
    }
    let operations: Vec<_> = stands(world)
        .into_iter()
        .filter_map(|(name, now)| {
            let next = followed(before.get(&name)?, &now)?;
            Some((name, now.op, next))
        })
        .collect();
    if operations.is_empty() {
        return command;
    }
    set(world, &operations, true);
    Box::new(WithFollowers { command, operations })
}

fn set(world: &World, operations: &[(String, Operation, Operation)], after: bool) {
    for (name, was, next) in operations {
        if let Some(e) = model::find_by_name(world, name) {
            e.entity_view(world).set(if after { next.clone() } else { was.clone() });
        }
    }
}

impl Command for WithFollowers {
    fn apply(&self, world: &World) {
        self.command.apply(world);
        set(world, &self.operations, true);
    }

    fn invert(&self, world: &World) {
        set(world, &self.operations, false);
        self.command.invert(world);
    }

    fn undo_refusal(&self) -> Option<&'static str> {
        self.command.undo_refusal()
    }
}
