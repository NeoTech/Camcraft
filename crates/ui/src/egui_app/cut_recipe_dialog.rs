//! Save and apply recipes from the browser context menu.
//! Provenance: our own dialog over CamCraft's recipe library and command.

use std::path::PathBuf;

use camcraft_app::cut_recipe::{self, CutRecipe, LibraryError};
use camcraft_app::operation::SrcRef;
use camcraft_app::{model, sketch};
use egui::{Context, Id, ScrollArea, Ui};

use crate::egui_app::{error_text, layout, window_chrome};
use crate::state::{CommandKind, GeoPick, State, UiTarget};

#[derive(Clone)]
enum Dialog {
    Save(SaveDraft),
    Apply(ApplyDraft),
}

#[derive(Clone)]
struct SaveDraft {
    operation: String,
    name: String,
    focus_name: bool,
    replace: Option<Box<CutRecipe>>,
    error: Option<String>,
}

#[derive(Clone)]
struct ApplyDraft {
    recipes: Result<Vec<CutRecipe>, String>,
    selected: Option<usize>,
    pick: Option<(SrcRef, String)>,
}

enum Action {
    Cancel,
    Save,
    Apply(SrcRef),
}

fn draft_id() -> Id {
    Id::unique("cut-recipe-draft")
}

#[cfg(test)]
pub(in crate::egui_app) fn set_test_library_path(ctx: &Context, path: PathBuf) {
    ctx.data_mut(|data| data.insert_temp(Id::unique("cut-recipe-test-library"), path));
}

fn library_path(_ctx: &Context) -> Result<PathBuf, String> {
    #[cfg(test)]
    if let Some(path) = _ctx.data(|data| data.get_temp(Id::unique("cut-recipe-test-library"))) {
        return Ok(path);
    }
    cut_recipe::user_dir()
        .map(|dir| cut_recipe::library_path(&dir))
        .ok_or_else(|| {
            format!(
                "no user folder for the recipe library - set {}",
                cut_recipe::ENV_VAR
            )
        })
}

pub(in crate::egui_app) fn open_save(ctx: &Context, operation: &str) {
    let draft = SaveDraft {
        operation: operation.to_owned(),
        name: String::new(),
        focus_name: true,
        replace: None,
        error: None,
    };
    ctx.data_mut(|data| data.insert_temp(draft_id(), Some(Dialog::Save(draft))));
}

pub(in crate::egui_app) fn open_apply(ctx: &Context, state: &State) {
    let recipes =
        library_path(ctx).and_then(|path| cut_recipe::load(&path).map_err(|e| e.to_string()));
    let draft = ApplyDraft {
        recipes,
        selected: None,
        pick: current_pick(state),
    };
    ctx.data_mut(|data| data.insert_temp(draft_id(), Some(Dialog::Apply(draft))));
}

fn current_pick(state: &State) -> Option<(SrcRef, String)> {
    // Feature picks update the open operation while leaving the selected model in place.
    if state.geo_pick == GeoPick::Model {
        selected_model_pick(state).or_else(|| operation_feature_pick(state))
    } else {
        operation_feature_pick(state).or_else(|| selected_model_pick(state))
    }
}

fn selected_model_pick(state: &State) -> Option<(SrcRef, String)> {
    let world = &state.world;
    let name = model::selected_names(world).into_iter().find(|name| {
        model::find_by_name(world, name).is_some_and(|entity| {
            sketch::is_sketch(world, &entity)
                || (model::is_model(world, &entity) && !model::is_fixture(world, &entity))
        })
    })?;
    Some((SrcRef::Entity(name.clone()), name))
}

fn operation_feature_pick(state: &State) -> Option<(SrcRef, String)> {
    let world = &state.world;
    let UiTarget::Operation(name) = state.pane_target() else {
        return None;
    };
    let entity = model::find_by_name(world, &name)?;
    let SrcRef::Selection(picks) = model::operation_of(world, &entity)?.src else {
        return None;
    };
    let label = match picks.as_slice() {
        [] => return None,
        [pick] => camcraft_app::pick::geo_label(world, pick),
        _ => format!("{} picked features", picks.len()),
    };
    Some((SrcRef::Selection(picks), label))
}

pub(super) fn window(ctx: &Context, state: &mut State) {
    let Some(mut draft) =
        ctx.data_mut(|data| data.remove_temp::<Option<Dialog>>(draft_id()).flatten())
    else {
        return;
    };
    let _span = crate::frame_cost::span("browser/cut_recipe_dialog");
    let mut response = window_chrome::modal(ctx, Id::unique("cut-recipe-dialog")).show(ctx, |ui| {
        ui.set_width(360.0_f32.min(ctx.content_rect().width() * 0.8));
        match &mut draft {
            Dialog::Save(save) => draw_save(ui, save),
            Dialog::Apply(apply) => draw_apply(ui, apply),
        }
    });
    let close = match (&mut draft, response.inner.take()) {
        (_, Some(Action::Cancel)) => true,
        (Dialog::Save(save), Some(Action::Save)) => save.submit(ctx, state),
        (Dialog::Apply(apply), Some(Action::Apply(src))) => {
            if let Ok(recipes) = &apply.recipes
                && let Some(recipe) = apply.selected.and_then(|index| recipes.get(index))
            {
                state.pending.push_back(CommandKind::ApplyCutRecipe {
                    recipe: Box::new(recipe.clone()),
                    src,
                });
            }
            true
        }
        _ => response.should_close(),
    };
    if !close {
        ctx.data_mut(|data| data.insert_temp(draft_id(), Some(draft)));
    }
}

fn draw_save(ui: &mut Ui, draft: &mut SaveDraft) -> Option<Action> {
    layout::guide::modal_title(ui, "Save as Cut Recipe");
    let (label, enabled) = if let Some(recipe) = &draft.replace {
        ui.label(format!("Replace '{}' in the recipe library?", recipe.name));
        ("Replace", true)
    } else {
        let name = layout::text_row(ui, "Recipe name", &mut draft.name, "cut-recipe-name", 210.0);
        if std::mem::take(&mut draft.focus_name) {
            name.request_focus();
        }
        ("Save", !draft.name.trim().is_empty())
    };
    if let Some(error) = &draft.error {
        error_text::error_text(ui, ui.visuals().error_fg_color, error);
    }
    ui.horizontal_wrapped(|ui| {
        if ui.add_enabled(enabled, egui::Button::new(label)).clicked() {
            Some(Action::Save)
        } else if ui.button("Cancel").clicked() {
            Some(Action::Cancel)
        } else {
            None
        }
    })
    .inner
}

impl SaveDraft {
    fn submit(&mut self, ctx: &Context, state: &mut State) -> bool {
        let result = (|| {
            let path = library_path(ctx)?;
            let recipe = match self.replace.as_deref() {
                Some(recipe) => recipe.clone(),
                None => CutRecipe::capture(&state.world, &self.operation, &self.name)?,
            };
            match cut_recipe::add(&path, recipe.clone(), self.replace.is_some()) {
                Ok(()) => {
                    state.status = format!("saved cut recipe '{}'", recipe.name);
                    Ok(true)
                }
                Err(LibraryError::Exists(_)) => {
                    self.replace = Some(Box::new(recipe));
                    Ok(false)
                }
                Err(err) => Err(err.to_string()),
            }
        })();
        match result {
            Ok(saved) => {
                self.error = None;
                saved
            }
            Err(error) => {
                self.error = Some(error);
                false
            }
        }
    }
}

fn draw_apply(ui: &mut Ui, draft: &mut ApplyDraft) -> Option<Action> {
    layout::guide::modal_title(ui, "Apply Cut Recipe");
    match &draft.recipes {
        Ok(recipes) if recipes.is_empty() => {
            ui.label("The recipe library is empty.");
        }
        Ok(recipes) => {
            ScrollArea::vertical().max_height(200.0).show(ui, |ui| {
                for (index, recipe) in recipes.iter().enumerate() {
                    if ui
                        .selectable_label(draft.selected == Some(index), &recipe.name)
                        .clicked()
                    {
                        draft.selected = Some(index);
                    }
                }
            });
        }
        Err(error) => {
            error_text::error_text(ui, ui.visuals().error_fg_color, error);
        }
    }
    if let Some((_, label)) = &draft.pick {
        ui.label(format!("Current pick is {label}"));
    }
    ui.horizontal_wrapped(|ui| {
        let selected = draft.selected.is_some();
        let use_pick = ui.add_enabled(
            selected && draft.pick.is_some(),
            egui::Button::new("Apply to Current Pick"),
        );
        let use_pick = if draft.pick.is_some() {
            use_pick
        } else {
            use_pick
                .on_disabled_hover_text("Pick a model or operation geometry and reopen this list.")
        };
        if use_pick.clicked()
            && let Some((src, _)) = &draft.pick
        {
            Some(Action::Apply(src.clone()))
        } else if ui
            .add_enabled(selected, egui::Button::new("Apply to Stock"))
            .clicked()
        {
            Some(Action::Apply(SrcRef::Stock))
        } else if ui.button("Cancel").clicked() {
            Some(Action::Cancel)
        } else {
            None
        }
    })
    .inner
}
