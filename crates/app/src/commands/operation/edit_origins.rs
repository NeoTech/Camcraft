//! What a change of the material says of an operation's numbers, a copy of an operation, and
//! the numbers that a suggestion states. The numbers that go down with a tool, a material or
//! a setup are changed in one place, `commands::follow`.
//! Provenance: our own commands.

use flecs_ecs::prelude::World;

use super::{CreateOperation, EditOperationParams};
use crate::commands::CommandError;
use crate::operation::numbers::{self, Cut};
use crate::operation::origins::{Number, Origin};
use crate::schema::Operation;
use crate::tool_change::{self, tool_named};

/// An operation's name, and the words on what it kept.
pub(in crate::commands) type Kept = (String, String);

/// The material of operation `name` goes from that of `from` to that of `to`: does a number
/// move, and the words on what it kept. Refused where the operation cannot have the numbers.
pub(in crate::commands) fn follow_material(world: &World, name: &str, op: &Operation, from: &Cut<'_>, to: &Cut<'_>) -> Result<(bool, Option<Kept>), CommandError> {
    let changed = numbers::follow(op, op, from, to, true, &[]);
    let u = crate::units::of(world);
    let mut said: Vec<String> = Vec::new();
    if from.material != to.material {
        said.extend(tool_change::material_words(op, &changed, to, u));
        said.extend(tool_change::unmarked_words(op, &changed, to, u));
        let now = Operation { params: changed.params.clone(), spindle_rpm: changed.spindle_rpm, ..op.clone() };
        said.extend(crate::operation::feed_hold::gives_more(&now, to, u));
    }
    let line = (!said.is_empty()).then(|| (name.to_owned(), said.join(" \u{b7} ")));
    let moves = changed.params != op.params || changed.spindle_rpm != op.spindle_rpm;
    if moves {
        EditOperationParams::new(world, name, changed.params)?;
    }
    Ok((moves, line))
}

/// `op`, a copy, with its numbers for the setup that it lands in: none above those that it
/// had where it was copied ([`remember`]).
pub(super) fn for_its_setup(world: &World, op: Operation) -> Operation {
    let Some(tool) = tool_named(world, &op.tool) else { return op };
    let to = Cut::of(world, op.setup.as_deref(), &op.tool, &tool);
    let changed = numbers::follow(&op, &op, &to, &to, true, &[]);
    Operation { params: changed.params, spindle_rpm: changed.spindle_rpm, origins: changed.origins, ..op }
}

/// `op` with the speed that its tool gives it here, for a copy that can land in another
/// setup.
#[must_use]
pub fn remember(world: &World, op: &Operation) -> Operation {
    let mut op = op.clone();
    if op.spindle_rpm.is_none() {
        op.origins.ran = tool_named(world, &op.tool).and_then(|tool| Cut::of(world, op.setup.as_deref(), &op.tool, &tool).tool_speed());
    }
    op
}

impl CreateOperation {
    /// The user gave the numbers `what` (their names in the file) of the new operation, also
    /// where its tool has the same.
    #[must_use]
    pub(crate) fn stating(mut self, what: &[String]) -> Self {
        for what in what {
            self.operation.origins.state(what);
        }
        self
    }

    /// Each number of the new operation was given: the settings that somebody saved.
    #[must_use]
    pub(super) fn all_stated(mut self) -> Self {
        for n in crate::operation::origins::read(&self.operation.params).numbers() {
            self.operation.origins.set(n, Origin::Typed);
        }
        self
    }
}

impl EditOperationParams {
    pub(in crate::commands) fn changes(&self) -> bool {
        self.next != self.prev
    }

    /// A suggestion stated the numbers `what`: with the row of the tool (`by_tool`) they
    /// are the tool's, else they are typed.
    pub(in crate::commands) fn suggested(mut self, by_tool: bool, what: &[(Number, f64)]) -> Self {
        for (n, v) in what {
            crate::operation::origins::set(&mut self.next.params, *n, *v);
            self.next.origins.set(*n, if by_tool { Origin::Given } else { Origin::Typed });
        }
        self
    }
}

/// " - cutting data seeded on 2 operation(s) - Op1: F1200 kept, ...".
pub(in crate::commands) fn said(seeded: &str, kept: &[Kept]) -> String {
    let mut out = if seeded.is_empty() { String::new() } else { format!(" - cutting data seeded on {seeded}") };
    if !kept.is_empty() {
        out.push_str(" - ");
        out.push_str(&kept.iter().map(|(name, words)| format!("{name}: {words}")).collect::<Vec<_>>().join("; "));
    }
    out
}
