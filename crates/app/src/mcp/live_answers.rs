//! What a person in front of the window approves with a live `confirm_fixtures_off` (#10170): the text of the
//! question with the name of each fixture, and the marks behind it. The yes runs only while the question is
//! still that one. A call that changed something after the approval gets no yes.
//!
//! Provenance: our own design (the decision of the lead on #10402), over the grant of `live.rs` (#1942). No
//! vendor material.

use flecs_ecs::prelude::World;
use serde_json::Value;

use crate::fixture_elsewhere;

/// The question that the window shows for one call.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Named {
    text: String,
    marks: Vec<Option<String>>,
}

impl Named {
    /// The question of the setup, with the name of each fixture.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }
}

/// The question that a yes of this call answers now. None: the call gives no yes.
#[must_use]
pub fn named(world: &World, tool: &str, args: &Value) -> Option<Named> {
    if tool != "confirm_fixtures_off" || args.get("off") != Some(&Value::Bool(true)) {
        return None;
    }
    let setup = args.get("setup").and_then(Value::as_str).unwrap_or_default();
    let open = fixture_elsewhere::questions(world).into_iter().find(|q| !q.answered && q.setup.as_deref() == Some(setup));
    Some(match open {
        Some(q) => Named { text: q.text(), marks: q.marks },
        None => Named { text: format!("no question of '{setup}' waits for an answer"), marks: Vec::new() },
    })
}

/// Why the approved call does not run: the question is another one than the window showed.
pub(super) fn changed(world: &World, tool: &str, args: &Value, shown: Option<&Named>) -> Option<String> {
    let now = named(world, tool, args)?;
    (shown != Some(&now)).then(|| {
        format!("{tool}: refused, the question is not the one that the window showed. Nothing was stored. Send the call again to approve this one: {}", now.text)
    })
}
