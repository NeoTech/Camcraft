//! The Tool group of the operation page, as its owner approved it (test version 3 of 24
//! December): the tool with its number, its kind and its size, the door to the library, one
//! spindle speed with the surface speed beside it, the coolant and the feeds in one block.
//! Which values run for the material stands under them, and the rest of the cutting data in a
//! part of its own that folds.
//!
//! The one speed is the operation's own (`spindle_row`); nothing in the block writes the tool.
//! Every edit is one of the page's draft.
//! Provenance: our own layout over the SolidCraft kit's rows; no vendor material.

use egui::{Id, Ui};

use camcraft_app::operation::OpParams;
use camcraft_app::{model, tool_numbers, units};

use crate::state::State;

use super::super::layout::{self, field_find};
use super::super::params_page::params_fields;
use super::super::theme::Tokens;
use super::super::{feeds_page, spindle_row};
use super::table::{GroupId, Rows};
use super::{groups, header};

/// The title of the part that folds.
const CUTTING_DATA: &str = "Cutting data";

/// "T2 · flat end mill Ø10.000", "T3 · drill Ø25.000 · 118°": the tool of the draft. The
/// number is the one that a program of its setup posts, or it is left out.
pub(super) fn tool_words(state: &State, setup: Option<&str>) -> Option<String> {
    let name = &state.op_ui.tool;
    let tool = model::find_by_name(&state.world, name).and_then(|e| model::tool_of(&state.world, &e))?;
    let number = tool_numbers::shown_in(&state.world, setup, name).map_or_else(String::new, |n| format!("T{n} \u{b7} "));
    let tip = if tool.tip_angle.is_finite() && tool.tip_angle > 0.0 { format!(" \u{b7} {:.0}\u{b0}", tool.tip_angle) } else { String::new() };
    Some(format!("{number}{} \u{d8}{}{tip}", tool.kind, units::len(tool.diameter, state.units(), 3)))
}

pub(super) fn tool(ui: &mut Ui, state: &mut State, rows: &Rows<'_>) {
    header::tool_row(ui, state, rows.live.is_some());
    if let Some(words) = tool_words(state, rows.setup) {
        layout::result(ui, &words);
    }
    header::kept_line(ui, state);
    if rows.live.is_some() {
        layout::prop_row(ui, "", |ui| header::library_door(ui, state));
    }
    let Some(op) = rows.live.map(|op| state.drafted_operation(rows.target, op.clone())) else {
        params_fields(ui, state, GroupId::Tool.section());
        return;
    };
    let its = model::find_by_name(&state.world, &op.tool).and_then(|e| model::tool_of(&state.world, &e));
    if let Some(t) = &its {
        spindle_row::row(ui, state, &op, t);
    }
    // A Drill has its feed beside its speed: the two are read as one, per revolution.
    let drill = matches!(op.params, OpParams::Drill { .. });
    if drill {
        params_fields(ui, state, GroupId::Tool.section());
    }
    header::coolant_row(ui, state, rows.live);
    if !drill {
        params_fields(ui, state, GroupId::Tool.section());
    }
    // The rows above can have edited the page: the words speak of what it shows now.
    let op = rows.live.map_or(op, |live| state.drafted_operation(rows.target, live.clone()));
    layout::end_rows(ui);
    feeds_page::source(ui, state, rows.target, &op);
    cutting_data(ui, state, rows.target, &op, rows.pal);
}

/// The rest of the cutting data, under a header of its own that says what the suggestion is.
fn cutting_data(ui: &mut Ui, state: &mut State, name: &str, op: &camcraft_app::schema::Operation, pal: &Tokens) {
    let key = Id::unique("op_page_cutting_data_folded");
    // A search for one of its rows opens it.
    let wanted = field_find::pending(ui.ctx()).is_some_and(|l| feeds_page::REST.contains(&l)) || feeds_page::REST.iter().any(|l| layout::field_mark::is(ui.ctx(), l));
    let open = wanted || !ui.ctx().data(|d| d.get_temp::<bool>(key)).unwrap_or(false);
    let summary = feeds_page::summary(state, op);
    let warn = ui.visuals().warn_fg_color;
    if groups::header(ui, pal, warn, CUTTING_DATA, &summary, &groups::Marks { warn: None, field: false, short: &[] }, open).clicked() {
        ui.ctx().data_mut(|d| d.insert_temp(key, open));
    }
    if open {
        feeds_page::rest(ui, state, name, op);
    }
}
