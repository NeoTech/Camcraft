//! The operations that use a tool, named in the question before the tool is
//! deleted. The delete itself is the command's: Undo brings the tool and every
//! operation back.
//! Provenance: CamCraft's own operation records; no vendor material.

use camcraft_app::{model, setup};

use crate::state::State;

impl State {
    /// The operations of the document that use the tool `name`, in program
    /// order. The operation of the open page counts with its unapplied choice.
    pub(crate) fn tool_users(&self, name: &str) -> Vec<String> {
        let w = &self.world;
        let mut users: Vec<String> = setup::operation_order(w)
            .into_iter()
            .filter(|(_, e)| model::operation_of(w, e).is_some_and(|op| op.tool == name))
            .map(|(op, _)| op)
            .collect();
        let drafted = self.op_ui.tool == name
            && !users.contains(&self.op_ui.name)
            && model::find_by_name(w, &self.op_ui.name).is_some_and(|e| model::is_operation(w, &e));
        if drafted {
            users.push(self.op_ui.name.clone());
        }
        users
    }
}
