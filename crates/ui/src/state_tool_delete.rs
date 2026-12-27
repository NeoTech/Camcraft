//! A tool that an operation uses is not removed: the refusal names the
//! operations. A check on top of the command, never instead of it.
//! Provenance: CamCraft's own operation records; no vendor material.

use camcraft_app::commands::DeleteTool;
use camcraft_app::{model, setup};

use crate::state::{ErrorScope, State};

impl State {
    /// The operations of the document that use the tool `name`, in program
    /// order. The operation of the open page counts with its unapplied choice.
    fn tool_users(&self, name: &str) -> Vec<String> {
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

    /// Why the tool `name` stays, or `None` when no operation uses it.
    pub(crate) fn tool_delete_refusal(&self, name: &str) -> Option<String> {
        let users = self.tool_users(name);
        (!users.is_empty()).then(|| format!("Cannot remove {name}. Used by {}", users.join(", ")))
    }

    pub(crate) fn run_delete_tool(&mut self, name: &str) {
        if let Some(why) = self.tool_delete_refusal(name) {
            self.refuse(ErrorScope::Tool, why);
            return;
        }
        match DeleteTool::new(&self.world, name) {
            Ok(command) => {
                self.history.execute(&self.world, command);
                self.doc_version += 1;
                *self.status = format!("deleted tool {name}");
            }
            Err(err) => self.refuse(ErrorScope::Tool, format!("tool not deleted: {err}")),
        }
    }
}
