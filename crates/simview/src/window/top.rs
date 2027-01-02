//! The top bar of the window (#9456): the name of the program, and the file
//! that the window shows, on the ground of an app bar of the look. It shows
//! no result: the check has it.
//! Provenance: our own layout over egui's panel and frame.

use egui::{Align, Label, Layout, Margin, RichText, Sense, Stroke, Ui, vec2};

use super::{file_of, look};

/// The height of the bar, in points.
pub(super) const HEIGHT: f32 = 36.0;

pub(super) fn show(ui: &mut Ui, path: &str) {
    let (ground, ink, rule) = look::bar(ui.visuals());
    let frame = egui::Frame::new().fill(ground).inner_margin(Margin::symmetric(12, 0));
    egui::Panel::top("sim-top").exact_size(HEIGHT).frame(frame).show_separator_line(false).show(ui, |ui| {
        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
            ui.label(RichText::new("CamCraft Simulator").strong().color(ink));
            let (between, _) = ui.allocate_exact_size(vec2(9.0, 16.0), Sense::hover());
            ui.painter().vline(between.center().x, between.y_range(), Stroke::new(1.0, rule));
            // The file takes the room that is left. egui has a text of its
            // own for a name that it cut, the name in full. It comes before
            // each other text, and a screen reader then gets it in the place
            // of the path. The path has the name, so that text is off.
            ui.add(Label::new(RichText::new(file_of(path)).color(ink)).truncate().show_tooltip_when_elided(false)).on_hover_text(path);
        });
    });
}
