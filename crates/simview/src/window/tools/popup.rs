//! The pop-up of a tool (#9456): a drawing of the tool from the side and its
//! sizes, as the checks read them. It shows the tool: it changes nothing.
//! Its button, the Escape key and a click beside it close it, and the keys
//! then go on from the row that opened it.
//! Provenance: our own dialog over egui's modal and grid.

use egui::{Id, Label, RichText, Stroke, StrokeKind};

use super::super::{View, rounded, weak};
use super::{drawing, name};
use crate::viewer::{End, Model, ToolRow};

/// The width of the sizes beside the drawing, and of the pop-up.
const SIZES_W: f32 = 270.0;
const WIDTH: f32 = drawing::SIZE.x + SIZES_W + 16.0;
const NOT_STATED: &str = "not stated";
/// What the pop-up is, under the sizes.
const NOTE: &str = "These are the sizes that the checks read. A check that needs a size that is not stated says NOT JUDGED in the findings. \
                    To change a tool, state it again with --tools or in the job, and start the window again.";

/// Each size of `row`: its name, its value in words, and what it is.
fn sizes(row: &ToolRow) -> Vec<(&'static str, String, &'static str)> {
    let mm = |value: f64| format!("{} mm", rounded(value));
    let band = |band: Option<(f64, f64)>, none: &str| band.map_or_else(|| none.to_owned(), |(d, l)| format!("{} x {} mm", rounded(d), rounded(l)));
    let end = match row.end {
        End::Flat if !row.end_stated => "not stated, cut as flat".to_owned(),
        End::Flat => "flat".to_owned(),
        End::Ball => "ball".to_owned(),
        End::Bull(corner) => format!("corner radius {}", mm(corner)),
        End::Drill(point) => format!("point of {} degrees", rounded(point)),
    };
    let moves = if row.moves == 1 { "1 move".to_owned() } else { format!("{} moves", row.moves) };
    let used = match row.lines {
        Some((first, last)) if first == last => format!("line {first}, {moves}"),
        Some((first, last)) => format!("lines {first} to {last}, {moves}"),
        None => "not used".to_owned(),
    };
    let centre = match row.center_cut {
        Some(true) => "yes",
        Some(false) => "no",
        None => NOT_STATED,
    };
    let mut sizes = vec![
        ("Diameter", mm(row.diameter), "The diameter of the cutter."),
        ("End", end, "The end of the cutter. A tool that states no end is cut as a flat end."),
        ("Flute length", row.flute.map_or_else(|| NOT_STATED.to_owned(), mm), "The length of the flutes, from the tip up."),
        ("Shank", band(row.shank, "none stated"), "The shank between the flutes and the holder: its diameter and its length."),
        ("Holder", band(row.holder, NOT_STATED), "The holder: its largest diameter and its length."),
        ("Whole length", row.length.map_or_else(|| "not known".to_owned(), mm), "From the tip to the gauge line. It is known where the flute length and the holder are stated."),
        ("Centre cutting", centre.to_owned(), "Whether the tool has an edge at its centre."),
        ("In the program", used, "The lines of the program that move this tool."),
    ];
    if row.probe {
        let probe = ("Probe", "yes".to_owned(), "A touch probe: it measures, and it cuts nothing.");
        if !row.end_stated {
            // It states no end, and it is not cut as a flat end.
            sizes[1] = probe;
        } else {
            sizes.insert(2, probe);
        }
    }
    sizes
}

/// The pop-up of the tool that a row of the list opened, over the window.
pub(in crate::window) fn show(ctx: &egui::Context, model: &Model, view: &mut View) {
    let Some(number) = view.tool else { return };
    let Some(row) = model.tools().iter().find(|row| row.number == number) else {
        view.tool = None;
        return;
    };
    let style = ctx.global_style();
    // The fill of a panel, on which each ink of the look reads.
    let frame = egui::Frame::window(&style).fill(style.visuals.panel_fill);
    let opened = std::mem::take(&mut view.tool_new);
    let modal = egui::Modal::new(Id::unique("sim-tool")).frame(frame).show(ctx, |ui| {
        ui.set_width(WIDTH);
        ui.heading(format!("Tool T{number}"));
        ui.label(name(row));
        ui.separator();
        ui.horizontal_top(|ui| {
            drawing::show(ui, row);
            egui::Grid::new("sim-tool-sizes").num_columns(2).spacing([12.0, 4.0]).show(ui, |ui| {
                let dim = weak(ui.visuals());
                for (what, value, about) in sizes(row) {
                    ui.colored_label(dim, what);
                    ui.label(value).on_hover_text(about);
                    ui.end_row();
                }
            });
        });
        ui.separator();
        ui.add(Label::new(RichText::new(NOTE).small().color(weak(ui.visuals()))).wrap());
        let close = ui.button("Close");
        if opened {
            // The keys go to the pop-up when it opens.
            close.request_focus();
        }
        if close.has_focus() {
            // The frame that a button of the ribbon has with the focus.
            ui.painter().rect_stroke(close.rect, 2.0, Stroke::new(2.0, ui.visuals().text_color()), StrokeKind::Outside);
        }
        close.clicked()
    });
    if modal.inner || modal.should_close() {
        // The keys go on from the row of this tool.
        view.tool_focus = view.tool.take();
        ctx.request_repaint();
    }
}
