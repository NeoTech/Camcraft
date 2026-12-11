//! #6442: the row action of a refusal that names its field. It opens the
//! operation, opens the section that holds the field, asks the property
//! page to scroll to the row (the field-find of #6443; a number or check
//! control also takes the focus, a combo does not) and, when the refusal
//! names a spot, looks at it (the Deviate bar's `frame_at`). It writes no
//! value: the user corrects the field and generates again. Selecting is
//! the app's ephemeral `Select`, which is not on the undo timeline.
//! Provenance: our own design over the field-find request; no vendor
//! material.

use camcraft_app::model;
use camcraft_app::operation::{self, OpType};

use crate::actions;
use crate::egui_app::layout::field_find;
use crate::egui_app::op_tabs::SEC_GEO;
use crate::state::{CommandKind, State, UiTarget};

/// One field that a refusal can name: the key the generator stores, the
/// kind whose page draws it, and the section that holds the row. The key
/// is the row's label on the page.
const FIELDS: &[(&str, OpType, usize)] = &[("Side", OpType::Chamfer2D, SEC_GEO), ("Side", OpType::Contour, SEC_GEO)];

/// The row to find and its section, for the stored `key` of an operation
/// of `kind`; `None` when this kind's page has no such row.
fn find(kind: OpType, key: &str) -> Option<(&'static str, usize)> {
    FIELDS.iter().find(|(k, t, _)| *k == key && *t == kind).map(|&(k, _, section)| (k, section))
}

/// Open the operation `name` at the field its stored failure names.
pub(crate) fn open(state: &mut State, ctx: &egui::Context, name: &str) {
    actions::target(state, UiTarget::Operation(name.to_owned()));
    state.pending.push_back(CommandKind::Select(Some(name.to_owned())));
    let Some(entity) = model::find_by_name(&state.world, name) else { return };
    let Some(failure) = operation::failure_of(&state.world, &entity) else { return };
    if let Some(at) = failure.at {
        actions::frame_at(state, at);
    }
    let kind = model::operation_of(&state.world, &entity).map(|op| op.params.kind());
    if let Some((label, section)) = kind.zip(failure.field.as_deref()).and_then(|(t, k)| find(t, k)) {
        state.op_tab = section;
        field_find::request(ctx, label);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_finds_its_row_only_on_the_kind_that_draws_it() {
        assert_eq!(find(OpType::Chamfer2D, "Side"), Some(("Side", SEC_GEO)));
        assert_eq!(find(OpType::Contour, "Side"), Some(("Side", SEC_GEO)));
        assert_eq!(find(OpType::Pocket, "Side"), None, "another kind");
        assert_eq!(find(OpType::Chamfer2D, "Stepdown"), None, "another key");
    }
}
