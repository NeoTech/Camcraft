//! Shared operation naming and application of saved cut recipes.
//! Provenance: our own UI adapter for CamCraft's ApplyCutRecipe command.

use camcraft_app::commands::ApplyCutRecipe;
use camcraft_app::cut_recipe::CutRecipe;
use camcraft_app::model;
use camcraft_app::operation::SrcRef;

use super::{ErrorScope, State};

impl State {
    pub(crate) fn next_operation_name(&self, label: &str) -> String {
        (1..)
            .map(|serial| format!("{label}{serial}"))
            .find(|candidate| model::find_by_name(&self.world, candidate).is_none())
            .unwrap_or_else(|| label.to_owned())
    }

    pub(super) fn apply_cut_recipe(&mut self, recipe: &CutRecipe, src: SrcRef) {
        let name = self.next_operation_name(recipe.params.kind().info().label);
        match ApplyCutRecipe::new(&self.world, recipe, &name, src) {
            Ok(command) => {
                self.history.execute(&self.world, command);
                self.doc_version += 1;
                self.status = format!("operation {name} created from cut recipe '{}'", recipe.name);
            }
            Err(err) => self.refuse(ErrorScope::Operation, err.to_string()),
        }
    }
}
