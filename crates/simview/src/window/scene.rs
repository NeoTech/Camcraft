//! The 3D view of the window (#2587, #9456): the picture of the cut stock
//! with the path of the tool and the tool drawn over it, under the cards of
//! `cards` and the view cube. It shows material, so it has no colour that
//! means good or bad.
//! Provenance: our own layout over egui's painter and widgets.

use egui::{Color32, ColorImage, Key, PointerButton, Rect, Role, Sense, Shape, Stroke, StrokeKind, TextureHandle, TextureOptions, Ui, WidgetInfo, pos2, vec2};

use super::{Kind, View, ink, look, weak};
use crate::playback::{Camera, Engine, Picture, Playback};
use crate::viewer::Model;

mod cards;
mod cube;
mod path;

pub use path::pen as path_pen;
pub(super) use path::sample as path_sample;

/// The most pixels of a picture, and the part of each side that is traced
/// while the eye or the playhead moves.
const PIXELS: f32 = 640.0 * 480.0;
const MOVING: f32 = 0.5;
/// How long the pane counts as moving after the last change, in seconds.
const SETTLE: f64 = 0.2;
/// The machine's edges: the spindle side, and the work side. Neither
/// means good or bad.
pub const HEAD: Color32 = Color32::from_rgb(0x8C, 0xC8, 0xFF);
pub const WORK: Color32 = Color32::from_gray(190);

#[derive(Default)]
pub(super) struct Scene {
    engine: Option<Result<Engine, String>>,
    camera: Option<Camera>,
    texture: Option<TextureHandle>,
    /// The playhead and the eye of the last frame, and when they changed.
    seen: Option<(f64, Camera)>,
    moved: f64,
    /// Whether the user turned the machine off, and the path of the tool.
    pub(super) no_machine: bool,
    pub(super) no_path: bool,
    /// The path as the last frame drew it.
    path: Option<path::Drawn>,
}

impl Scene {
    pub(super) fn picture(&self) -> Option<&Picture> {
        self.engine.as_ref()?.as_ref().ok()?.picture()
    }

    pub(super) fn camera(&self) -> Option<Camera> {
        self.camera
    }

    /// Fit the eye to the stock again, at the next draw.
    pub(super) fn fit(&mut self) {
        self.camera = None;
    }
}

/// What the view says of its picture, each with its colour. A card shows
/// them: a text on the picture itself does not always read.
type Notes = Vec<(Color32, String)>;

/// Why there is no playback, in full. It scrolls if it takes over half
/// of the height.
pub(super) fn refused(ui: &mut Ui, why: &str) {
    let most = 0.5 * ui.available_height();
    egui::ScrollArea::vertical().id_salt("sim-refusal").max_height(most).auto_shrink([false, true]).show(ui, |ui| {
        ui.strong("No 3D playback of this program");
        ui.label(why);
        ui.colored_label(weak(ui.visuals()), "The findings and the result below do not change.");
    });
    ui.separator();
}

/// The picture in all of `ui`, and the cards over it.
pub(super) fn show(ui: &mut Ui, path: &str, model: &mut Model, view: &mut View) {
    let Some(playback) = model.playback_mut() else { return };
    let (pane, notes) = picture(ui, playback, &mut view.scene);
    // Over the picture, so that the keyboard user sees where the keys go.
    if pane.has_focus() {
        let stroke = Stroke::new(2.0, ui.visuals().text_color());
        ui.painter().rect_stroke(pane.rect, 0.0, stroke, StrokeKind::Inside);
    }
    cards::show(ui, pane.rect, path, model, view, &notes);
}

/// The size to trace for a pane of `size` points.
fn frame_of(size: egui::Vec2, moving: bool) -> (u32, u32) {
    let fit = (PIXELS / (size.x * size.y).max(1.0)).sqrt().min(1.0);
    let scale = if moving { fit * MOVING } else { fit };
    ((size.x * scale).max(1.0) as u32, (size.y * scale).max(1.0) as u32)
}

fn image(picture: &Picture) -> ColorImage {
    let grey = |s: &u8| match s {
        0 => Color32::TRANSPARENT,
        s => {
            let light = 40 + (u16::from(*s) * 180 / 255) as u8;
            Color32::from_rgb(light, light, light.saturating_add(8))
        }
    };
    ColorImage::new([picture.w as usize, picture.h as usize], picture.shade.iter().map(grey).collect())
}

fn steer(ui: &Ui, response: &egui::Response, camera: &mut Camera) {
    // egui gives no focus on a click by itself: the arrow keys need it.
    if response.clicked() || response.drag_started() {
        response.request_focus();
    }
    let drag = response.drag_delta();
    if response.dragged_by(PointerButton::Primary) && !ui.input(|i| i.modifiers.shift) {
        camera.orbit(-0.01 * f64::from(drag.x), 0.01 * f64::from(drag.y));
    } else if response.dragged() {
        camera.pan(f64::from(drag.x), f64::from(drag.y), f64::from(response.rect.height()));
    }
    if response.hovered() {
        let (scroll, pinch) = ui.input(|i| (i.smooth_scroll_delta().y, i.zoom_delta()));
        camera.zoom(f64::from((0.005 * scroll).exp() * pinch));
    }
    if response.has_focus() {
        // Else egui moves the focus away on an arrow key. Tab still leaves.
        let arrows = egui::EventFilter { horizontal_arrows: true, vertical_arrows: true, ..Default::default() };
        ui.memory_mut(|m| m.set_focus_lock_filter(response.id, arrows));
        let pressed = |key| ui.input(|i| i.key_pressed(key));
        for (key, azimuth, elevation) in [(Key::ArrowLeft, -0.1, 0.0), (Key::ArrowRight, 0.1, 0.0), (Key::ArrowUp, 0.0, 0.1), (Key::ArrowDown, 0.0, -0.1)] {
            if pressed(key) {
                camera.orbit(azimuth, elevation);
            }
        }
    }
}

fn picture(ui: &mut Ui, playback: &Playback, scene: &mut Scene) -> (egui::Response, Notes) {
    let (rect, _) = ui.allocate_exact_size(ui.available_size().max(vec2(1.0, 1.0)), Sense::hover());
    let response = ui.interact(rect, egui::Id::unique("sim-picture"), Sense::click_and_drag());
    response.widget_info(|| WidgetInfo::labeled(Role::Image, true, "3D picture of the stock"));
    let visuals = ui.visuals().clone();
    ui.painter().rect_filled(rect, 0.0, look::view_ground(&visuals));
    let mut notes = Notes::new();
    let engine = scene.engine.get_or_insert_with(|| Engine::spawn(playback));
    let (lo, hi) = playback.view_bounds();
    let camera = scene.camera.get_or_insert_with(|| Camera::fit(lo, hi, f64::from(rect.width() / rect.height())));
    steer(ui, &response, camera);
    let camera = *camera;
    let now = ui.input(|i| i.time);
    let (at, frac) = (playback.transport.at(), playback.transport.frac());
    let state = (playback.transport.position(), camera);
    if scene.seen.replace(state).is_some_and(|last| last != state) {
        scene.moved = now;
    }
    let moving = playback.transport.playing() || response.dragged() || (scene.moved > 0.0 && now - scene.moved < SETTLE);
    let (w, h) = frame_of(rect.size(), moving);
    let driven = match engine {
        Ok(engine) => engine.drive(at, frac, camera, w, h).map(|new| (engine, new)),
        Err(why) => Err(why.clone()),
    };
    let (engine, new) = match driven {
        Ok(ready) => ready,
        Err(why) => {
            notes.push((ink(&visuals, Kind::Fail), "The 3D playback stopped".to_owned()));
            notes.push((visuals.text_color(), why.clone()));
            scene.engine = Some(Err(why));
            return (response, notes);
        }
    };
    if moving || engine.busy() {
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(30));
    }
    let Some(picture) = engine.picture() else {
        notes.push((visuals.text_color(), "Drawing the stock...".to_owned()));
        return (response, notes);
    };
    if new {
        match &mut scene.texture {
            Some(texture) => texture.set(image(picture), TextureOptions::LINEAR),
            None => scene.texture = Some(ui.ctx().load_texture("sim-picture", image(picture), TextureOptions::LINEAR)),
        }
    }
    let shown = fitted(rect, picture);
    if let Some(texture) = &scene.texture {
        ui.painter_at(rect).image(texture.id(), shown, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
    }
    // The path is under the tool, and each is from the picture's own eye.
    let part = if scene.no_path { None } else { path::show(ui, rect, shown, playback, picture, &mut scene.path) };
    tool(ui, rect, shown, playback, picture);
    let holes = (picture.unresolved > 0).then(|| format!("{} pixels could not be drawn", picture.unresolved));
    notes.extend(playback.behind(picture.at).into_iter().chain(holes).chain(part).map(|text| (visuals.text_color(), text)));
    // A machine that is not drawn at all is named in the status bar.
    if !scene.no_machine
        && playback.machine().is_ok()
        && let Err(why) = machine(ui, rect, playback, picture)
    {
        notes.push((visuals.text_color(), format!("The machine does not pose here: {why}")));
    }
    (response, notes)
}

/// The edges of the machine over the picture, from the picture's own eye
/// and at its playhead: the spindle side and the work side in two colours,
/// dark under light so that they read on any ground.
///
/// # Errors
/// Why the machine does not pose at the playhead of the picture.
fn machine(ui: &Ui, rect: Rect, playback: &Playback, picture: &Picture) -> Result<(), String> {
    let shown = fitted(rect, picture);
    let painter = ui.painter_at(rect);
    let edges = playback.machine_at(picture.at, picture.frac)?;
    let (w, h) = (f64::from(shown.width()), f64::from(shown.height()));
    let place = |(x, y): (f64, f64)| shown.min + vec2(x as f32, y as f32);
    let lines: Vec<_> = edges
        .iter()
        .filter_map(|e| picture.camera.project_line([e.from, e.to], w, h).map(|[a, b]| (place(a), place(b), e.head)))
        .collect();
    for (a, b, _) in &lines {
        painter.line_segment([*a, *b], Stroke::new(2.0, Color32::from_black_alpha(140)));
    }
    for (a, b, head) in &lines {
        let colour = if *head { HEAD } else { WORK };
        painter.line_segment([*a, *b], Stroke::new(1.0, colour));
    }
    Ok(())
}

/// Where a picture is shown in `rect`: fitted, its aspect kept.
fn fitted(rect: Rect, picture: &Picture) -> Rect {
    let size = vec2(picture.w as f32, picture.h as f32);
    Rect::from_center_size(rect.center(), size * (rect.width() / size.x).min(rect.height() / size.y))
}

/// The tool over a picture that is shown in `shown`, from the picture's own eye.
fn tool(ui: &Ui, rect: Rect, shown: Rect, playback: &Playback, picture: &Picture) {
    let painter = ui.painter_at(rect);
    let Some(tool) = playback.tool_at(picture.at, picture.frac) else { return };
    let (w, h) = (f64::from(shown.width()), f64::from(shown.height()));
    // Dark under light, so that the lines read on any ground.
    for stroke in [Stroke::new(3.0, Color32::BLACK), Stroke::new(1.0, Color32::WHITE)] {
        for line in tool.outline(&picture.camera) {
            let points: Option<Vec<_>> = line
                .iter()
                .map(|p| picture.camera.project(*p, w, h).map(|(x, y)| shown.min + vec2(x as f32, y as f32)))
                .collect();
            if let Some(points) = points {
                painter.add(Shape::line(points, stroke));
            }
        }
    }
}
