//! The ribbon of the window (#9456): what the 3D view shows (the path of the
//! tool, the machine, the findings), the fit of the eye, and the key to the
//! lines of the path. A button has an icon over its name, and the buttons
//! are in named groups. A switch that is on has the ground and the ink of a
//! selection, and a frame in that ink: the ground alone does not read on the
//! ribbon.
//! Provenance: our own layout and our own line icons over egui's painter.

use egui::{Align, Align2, Id, Label, Layout, Margin, Rect, RichText, Role, Sense, Shape, Stroke, StrokeKind, TextStyle, Ui, WidgetInfo, pos2, vec2};

use super::{View, look, scene, weak};
use crate::viewer::Model;

/// The height of the ribbon, and the size of a button, in points.
pub(super) const HEIGHT: f32 = 72.0;
const BUTTON: egui::Vec2 = vec2(68.0, 48.0);
/// The side of the box that an icon is painted in.
const ICON: f32 = 20.0;
/// How far the frame of the focus is inside the edge of a button: the frame
/// of a switch that is on is at the edge, and one point is between the two.
const FOCUS_IN: f32 = 2.0;
/// The width of the key to the lines of the path, and of a sample in it.
const KEY: f32 = 84.0;
const SAMPLE: f32 = 26.0;
/// What the key shows, for a screen reader, and what the pointer shows on it.
const KEY_NAME: &str = "A whole line of the path is a feed. A dashed line is a rapid.";
const KEY_ABOUT: &str = "The path shows where the tool goes. It is not a result of the check.";

/// The lines of an icon, in a box of 24 by 24.
type Icon = &'static [&'static [[f32; 2]]];

/// A path that goes up and down, as the passes of a tool.
const TOOLPATH: Icon = &[&[[3.0, 18.75], [3.0, 5.25], [8.25, 5.25], [8.25, 18.75], [13.5, 18.75], [13.5, 5.25], [19.0, 5.25]]];
/// A column with a head over a table.
const MACHINE: Icon = &[&[[4.5, 21.0], [4.5, 3.0], [15.0, 3.0], [15.0, 9.0], [9.75, 9.0]], &[[2.25, 21.0], [21.75, 21.0]]];
/// Three rows of a list, each with its mark.
const FINDINGS: Icon = &[
    &[[4.0, 6.0], [5.5, 6.0]],
    &[[8.5, 6.0], [20.0, 6.0]],
    &[[4.0, 12.0], [5.5, 12.0]],
    &[[8.5, 12.0], [20.0, 12.0]],
    &[[4.0, 18.0], [5.5, 18.0]],
    &[[8.5, 18.0], [20.0, 18.0]],
];
/// The four corners of a frame about a square.
const FIT: Icon = &[
    &[[3.0, 8.25], [3.0, 3.0], [8.25, 3.0]],
    &[[15.75, 3.0], [21.0, 3.0], [21.0, 8.25]],
    &[[21.0, 15.75], [21.0, 21.0], [15.75, 21.0]],
    &[[8.25, 21.0], [3.0, 21.0], [3.0, 15.75]],
    &[[8.25, 8.25], [15.75, 8.25], [15.75, 15.75], [8.25, 15.75], [8.25, 8.25]],
];

/// A button: `icon` over `name`. `on` is the state of a switch, and `None`
/// for a button that does one thing. The pointer and a screen reader get
/// `about`. The id is the button's own, so that it keeps the focus while
/// another button comes or goes. Gives whether it was clicked.
fn button(ui: &mut Ui, name: &'static str, about: &str, icon: Icon, on: Option<bool>) -> bool {
    let (rect, _) = ui.allocate_exact_size(BUTTON, Sense::hover());
    let response = ui.interact(rect, Id::unique(("sim-ribbon", name)), Sense::click());
    let clicked = response.clicked();
    // A switch shows the state that the click gives it, in the frame of the
    // click. What it turns on or off is drawn after the ribbon, in that frame.
    let on = on.map(|on| on != clicked);
    response.widget_info(|| match on {
        Some(on) => WidgetInfo::selected(Role::Button, true, on, name),
        None => WidgetInfo::labeled(Role::Button, true, name),
    });
    let visuals = ui.visuals().clone();
    let colours = look::ribbon(&visuals);
    let pressed = on == Some(true);
    let radius = visuals.widgets.inactive.corner_radius;
    if pressed {
        // The ground of a selection is near to the ground of the ribbon: the
        // frame, in the ink of the selection, is what says that the switch is on.
        ui.painter().rect(rect, radius, visuals.selection.bg_fill, Stroke::new(1.0, look::on_selection(&visuals)), StrokeKind::Inside);
    } else if response.hovered() {
        ui.painter().rect_filled(rect, radius, colours.hover);
    }
    if response.has_focus() {
        // So that the keyboard user sees where the keys go. It is inside the
        // frame of a switch that is on, with a gap: neither hides the other.
        ui.painter().rect_stroke(rect.shrink(FOCUS_IN), radius, Stroke::new(2.0, visuals.text_color()), StrokeKind::Inside);
    }
    let (ink, line) = if pressed { (look::on_selection(&visuals), look::on_selection(&visuals)) } else { (visuals.text_color(), colours.icon) };
    let corner = pos2(rect.center().x - 0.5 * ICON, rect.top() + 6.0);
    for part in icon {
        let points = part.iter().map(|[x, y]| corner + vec2(*x, *y) * (ICON / 24.0)).collect();
        ui.painter().add(Shape::line(points, Stroke::new(1.5, line)));
    }
    let font = TextStyle::Small.resolve(ui.style());
    ui.painter().text(pos2(rect.center().x, rect.bottom() - 5.0), Align2::CENTER_BOTTOM, name, font, ink);
    response.on_hover_text(about);
    clicked
}

/// Buttons in a row, over the name of their group.
fn group(ui: &mut Ui, name: &str, add: impl FnOnce(&mut Ui)) {
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing = vec2(2.0, 2.0);
        ui.horizontal(add);
        let room = vec2(ui.min_rect().width(), ui.text_style_height(&TextStyle::Small));
        ui.allocate_ui_with_layout(room, Layout::top_down(Align::Center), |ui| {
            ui.add(Label::new(RichText::new(name).small().color(weak(ui.visuals()))));
        });
    });
}

/// The key to the lines of the path: a sample of each kind of line, in the
/// pens of the path, with its name. A colour of the path names a kind of
/// move, and the key says which.
fn key(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(vec2(KEY, BUTTON.y), Sense::hover());
    let response = ui.interact(rect, Id::unique("sim-ribbon-key"), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, KEY_NAME));
    let (font, ink) = (TextStyle::Small.resolve(ui.style()), ui.visuals().text_color());
    for (rapid, name, down) in [(false, "Feed", 14.0), (true, "Rapid", 34.0)] {
        let from = pos2(rect.left() + 4.0, rect.top() + down);
        scene::path_sample(ui.painter(), Rect::from_min_max(from - vec2(0.0, 4.0), from + vec2(SAMPLE, 4.0)), rapid);
        ui.painter().text(from + vec2(SAMPLE + 8.0, 0.0), Align2::LEFT_CENTER, name, font.clone(), ink);
    }
    response.on_hover_text(KEY_ABOUT);
}

/// The rule between two groups.
fn rule(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(vec2(9.0, HEIGHT - 12.0), Sense::hover());
    ui.painter().vline(rect.center().x, rect.y_range(), Stroke::new(1.0, look::ribbon(ui.visuals()).rule));
}

/// The ribbon over the 3D view of a program that has a playback.
pub(super) fn show(ui: &mut Ui, model: &Model, view: &mut View) {
    let Some(Ok(playback)) = model.playback() else { return };
    // A machine that is not drawn has no switch: the status bar says why.
    let machine = playback.machine().is_ok();
    let frame = egui::Frame::new().fill(ui.visuals().panel_fill).inner_margin(Margin::symmetric(8, 4));
    egui::Panel::top("sim-ribbon").exact_size(HEIGHT).frame(frame).show(ui, |ui| {
        ui.horizontal_top(|ui| {
            group(ui, "Show", |ui| {
                let scene = &mut view.scene;
                if button(ui, "Toolpath", "Show or hide the path of the tool", TOOLPATH, Some(!scene.no_path)) {
                    scene.no_path = !scene.no_path;
                }
                if machine && button(ui, "Machine", "Show or hide the machine", MACHINE, Some(!scene.no_machine)) {
                    scene.no_machine = !scene.no_machine;
                }
                let open = view.checks == Some(true);
                if button(ui, "Findings", "Show or hide the findings of the check", FINDINGS, Some(open)) {
                    view.checks = Some(!open);
                    // The click has the last word: a finding that waits for its card does not open it again.
                    view.to_finding = None;
                }
            });
            rule(ui);
            group(ui, "View", |ui| {
                if button(ui, "Fit view", "Fit the eye to the stock", FIT, None) {
                    view.scene.fit();
                }
            });
            if !view.scene.no_path {
                rule(ui);
                group(ui, "Path lines", key);
            }
        });
    });
}
