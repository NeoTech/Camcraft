//! #2221: confirm the frame and temporary T assignments before playback.
//! Provenance: CamCraft's kit dialog, tool library and XYZ editor.
use camcraft_app::units::Unit;
use camcraft_app::{nc_sim::BoreEdge, tools::ToolKind};
use egui::{Id, Ui};
use solidcraft_ui_kit::Action;

use super::{fields, kit_window, layout, xyz_rows};
use crate::{
    nc::{self, Setup},
    state::State,
};

/// The dialog owns its draft, including the original bytes decoded once.
/// The world stays untouched even if a library tool overrides a document T.
pub(super) fn show(ctx: &egui::Context, state: &mut State) {
    if state.nc.job.preparing() {
        let mut cancel = false;
        let closed = kit_window::closable(ctx, Id::unique("nc-preparing"), ("folder", "Open G-code"), 350.0, |ui| {
            ui.label("Checking the program against stock…");
            cancel = layout::kit_button(ui, true, false, "Cancel playback").clicked();
        });
        if closed || cancel {
            nc::cancel_preparation(state);
        }
        return;
    }
    let Some(mut setup) = state.nc.setup.take() else {
        return;
    };
    let _span = crate::frame_cost::span("ui/nc.setup");
    setup.refresh(state);
    let mut library = false;
    let id = Id::unique("nc-setup");
    let footer = ("Start playback", "Cancel", None);
    let ready = setup.ready() && !state.nc.job.busy();
    let (closed, action) = kit_window::dialog(ctx, id, ("folder", "Open G-code"), 490.0, footer, ready, |ui| {
        if state.nc.job.busy() {
            ui.weak("Finishing the previous calculation…");
        }
        let file = setup.path.file_name().unwrap_or_default().to_string_lossy();
        ui.add(egui::Label::new(egui::RichText::new(file).strong()).truncate()).on_hover_text(setup.path.display().to_string());
        control(ui, &mut setup);
        for (name, value) in &setup.facts {
            layout::prop_row_wide(ui, name, ui.available_width() * 0.75, |ui| {
                ui.add(egui::Label::new(value).truncate()).on_hover_text(value);
            });
        }
        layout::end_rows(ui);
        start_point(ui, &mut setup);
        setup.refresh(state);
        layout::kit_checkbox(ui, &mut setup.confirmed, "I checked the initial tool position");
        ui.horizontal(|ui| {
            ui.strong("Tool assignments");
            library = layout::kit_button(ui, true, false, "Load library…")
                .on_hover_text("Use a .camtools file for this playback")
                .clicked();
        });
        if tools(ui, &mut setup) {
            setup.remap(state);
        }
        boring_edges(ui, &mut setup);
        let edge_problem = setup.edge_problem();
        let why = setup
            .problem
            .as_deref()
            .or_else(|| (!setup.has_stock).then_some("Add stock to this setup before playback."))
            .or_else(|| setup.mapped.reasons.first().map(String::as_str))
            .or(edge_problem.as_deref())
            .or_else(|| state.issues_view.reasons.get("Open G-code"));
        if let Some(why) = why {
            super::error_text::error_text(ui, ui.visuals().error_fg_color, why);
        }
    });
    if closed || action == Action::Cancel {
        state.clear_reason("Open G-code");
        return;
    }
    state.nc.setup = Some(setup);
    if library {
        nc::pick(state, true);
    } else if action == Action::Ok {
        // The kit sampled validity before this frame's possible edits.
        // start checks the refreshed draft again.
        nc::start(state);
    }
}

fn control(ui: &mut Ui, setup: &mut Setup) {
    let controls = &setup.controls;
    let mut selected = controls.iter().position(|(id, _)| *id == setup.inputs.dialect).unwrap_or(controls.len());
    layout::prop_row_wide(ui, "Control", ui.available_width() * 0.75, |ui| {
        if fields::combo_with_missing(ui, "nc-control", &mut selected, &setup.control_names, Some("Select control…")).changed()
            && let Some((id, _)) = controls.get(selected)
        {
            setup.inputs.dialect = (*id).into();
        }
    });
}

fn start_point(ui: &mut Ui, setup: &mut Setup) {
    let inputs = &mut setup.inputs;
    let turning = inputs.dialect.ends_with("-lathe");
    ui.strong(if turning { "Initial tool position · X radius, Y = 0" } else { "Initial tool position" })
        .on_hover_text("Programmed point in the first work coordinate system, before the first move");
    let tip = inputs.initial_mm.get_or_insert([0.0; 3]);
    if let Some(value) = xyz_rows::xyz_rows(ui, Unit::Millimeters, "Initial tool position", "nc-start", *tip, None) {
        *tip = value;
    }
    layout::group_open(ui, "Reference positions", None, false, |ui| {
        if inputs.dialect == "klartext" {
            let mut enabled = inputs.max_z_mm.is_some();
            if layout::kit_checkbox(ui, &mut enabled, "Tool axis traverse limit").changed() {
                inputs.max_z_mm = enabled.then_some(0.0);
            }
            if let Some(z) = &mut inputs.max_z_mm {
                layout::prop_row(ui, "Maximum Z", |ui| layout::value_with_unit(ui, z, "mm", 0.1));
            }
        } else {
            ui.label("Machine coordinates for the active work offset and return moves");
            if turning {
                ui.weak("Enter X as a radius. Return positions share the work origin’s Y.");
            }
            reference(ui, "Work origin", &mut inputs.work_origin_mm);
            reference(ui, "G28", &mut inputs.g28_mm);
            reference(ui, "G30", &mut inputs.g30_mm);
        }
    });
}

fn reference(ui: &mut Ui, name: &str, point: &mut Option<[f64; 3]>) {
    let mut enabled = point.is_some();
    if layout::kit_checkbox(ui, &mut enabled, name).changed() {
        *point = enabled.then_some([0.0; 3]);
    }
    if let Some(p) = point
        && let Some(next) = xyz_rows::xyz_rows(ui, Unit::Millimeters, name, "nc-ref", *p, None)
    {
        *p = next;
    }
}

fn tools(ui: &mut Ui, setup: &mut Setup) -> bool {
    let mut changed = false;
    let items = &mut setup.menu;
    for station in &setup.stations {
        let id = &station.label;
        let selected = station.active;
        let shown = selected.and_then(|index| setup.choices.get(index)).map_or("Assign tool…", |choice| &choice.label);
        if let Some(row) = selected {
            items[row].selected = true;
        }
        let width = ui.available_width() * 0.75;
        layout::prop_row_wide(ui, id, width, |ui| {
            let (r, pick) = layout::searchable_combo(ui, id, shown, width, items);
            layout::name_by_row(ui, r).on_hover_text(shown);
            if let Some(i) = pick {
                if selected != Some(i) {
                    setup.opts.bore_edges.remove(&station.number);
                }
                setup.selected.insert(station.number, i);
                changed = true;
            }
        });
        if let Some(row) = selected {
            items[row].selected = false;
        }
    }
    layout::end_rows(ui);
    changed
}

fn boring_edges(ui: &mut Ui, setup: &mut Setup) {
    if !setup.inputs.dialect.ends_with("-lathe") {
        return;
    }
    for station in &setup.stations {
        let n = station.number;
        let Some(t) = setup.mapped.get(n) else {
            continue;
        };
        if station.active.is_none() || t.tool.kind != ToolKind::Bore || t.tool.lathe_orientation() != Some(3) {
            continue;
        }
        ui.push_id(("boring-edge", n), |ui| {
            let edges = &mut setup.opts.bore_edges;
            let mut enabled = edges.contains_key(&n);
            let label = format!("T{n} · Straight boring edge");
            if layout::kit_checkbox(ui, &mut enabled, &label).changed() {
                if enabled {
                    edges.insert(n, BoreEdge { length_mm: 0.0, angle_deg: 0.0 });
                } else {
                    edges.remove(&n);
                }
            }
            let r = t.tool.nose_radius;
            if let Some(edge) = edges.get_mut(&n) {
                ui.weak(format!("Both ends R{r} mm · Angle from inward radial toward +Z"));
                layout::prop_row(ui, "Tangent length", |ui| layout::value_with_unit(ui, &mut edge.length_mm, "mm", 0.05));
                layout::prop_row(ui, "Edge angle", |ui| layout::value_with_unit(ui, &mut edge.angle_deg, "°", 0.5));
                layout::end_rows(ui);
            } else {
                ui.weak(format!("Nose only · R{r} mm. Wider passes can leave rings in the preview."));
            }
        });
    }
}
