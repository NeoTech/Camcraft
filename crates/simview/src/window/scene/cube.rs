//! The view cube of the 3D view (#9456): a small cube that stands in the eye
//! as the work frame does. A click on a face looks at that face, a drag
//! turns the eye, the arrow keys turn the eye to the next face, and the
//! Enter key looks at the nearest face.
//! Provenance: our own widget over egui's painter; the picture of the cube
//! is a parallel projection on the basis of the eye (textbook).

use std::f64::consts::FRAC_PI_2;

use egui::{FontId, Key, PointerButton, Pos2, Rect, Response, Role, Sense, Shape, Stroke, Ui, WidgetInfo, vec2};

use super::super::look;
use crate::playback::Camera;

/// The width and the height of the place of the cube, and half of an edge
/// of the cube, in points.
pub(super) const SIZE: f32 = 92.0;
const HALF: f32 = 23.0;
/// A face shows when it is turned to the eye by more than this: the cosine
/// of the angle. It has its name when it is turned by more than `NAMED`,
/// and the name is on the face in full.
const SHOWN: f64 = 0.05;
const NAMED: f64 = 0.45;

/// A face of the cube: its name, the axis and the sign of its normal, and
/// the azimuth and the elevation of an eye that looks at it.
struct Face {
    name: &'static str,
    axis: usize,
    sign: f64,
    from: (f64, f64),
}

/// The eye looks at the top and at the bottom with X to the right.
const FACES: [Face; 6] = [
    Face { name: "Front", axis: 1, sign: -1.0, from: (-FRAC_PI_2, 0.0) },
    Face { name: "Right", axis: 0, sign: 1.0, from: (0.0, 0.0) },
    Face { name: "Back", axis: 1, sign: 1.0, from: (FRAC_PI_2, 0.0) },
    Face { name: "Left", axis: 0, sign: -1.0, from: (2.0 * FRAC_PI_2, 0.0) },
    Face { name: "Top", axis: 2, sign: 1.0, from: (-FRAC_PI_2, FRAC_PI_2) },
    Face { name: "Bottom", axis: 2, sign: -1.0, from: (-FRAC_PI_2, -FRAC_PI_2) },
];

/// A face as the eye has it: its corners and its middle in the view, and
/// the cosine of the angle that it is turned to the eye by.
struct Seen {
    face: &'static Face,
    corners: [Pos2; 4],
    middle: Pos2,
    turned: f64,
}

/// The faces that the eye `camera` has, about `centre`.
fn seen(camera: &Camera, centre: Pos2) -> Vec<Seen> {
    let Some(eye) = camera.preview() else { return Vec::new() };
    let (right, up, fwd) = ([eye.right.x, eye.right.y, eye.right.z], [eye.up.x, eye.up.y, eye.up.z], [eye.fwd.x, eye.fwd.y, eye.fwd.z]);
    let dot = |a: [f64; 3], b: [f64; 3]| a.iter().zip(b).map(|(a, b)| a * b).sum::<f64>();
    let place = |p: [f64; 3]| centre + vec2(dot(p, right) as f32, -dot(p, up) as f32) * HALF;
    FACES
        .iter()
        .filter_map(|face| {
            let mut normal = [0.0; 3];
            normal[face.axis] = face.sign;
            let turned = -dot(normal, fwd);
            // The corners in turn about the face: the two other axes.
            let (i, j) = ((face.axis + 1) % 3, (face.axis + 2) % 3);
            let corner = |a: f64, b: f64| {
                let mut p = normal;
                (p[i], p[j]) = (a, b);
                place(p)
            };
            let corners = [corner(-1.0, -1.0), corner(1.0, -1.0), corner(1.0, 1.0), corner(-1.0, 1.0)];
            (turned > SHOWN).then(|| Seen { face, corners, middle: place(normal), turned })
        })
        .collect()
}

/// Whether `at` is in the four-sided `corners`: on one side of each edge.
fn holds(corners: &[Pos2; 4], at: Pos2) -> bool {
    let side = |k: usize| {
        let (a, b) = (corners[k], corners[(k + 1) % 4]);
        (b.x - a.x) * (at.y - a.y) - (b.y - a.y) * (at.x - a.x)
    };
    let sides = [side(0), side(1), side(2), side(3)];
    sides.iter().all(|s| *s >= 0.0) || sides.iter().all(|s| *s <= 0.0)
}

/// The quarter turn after `azimuth` to the side of `step`.
fn quarter(azimuth: f64, step: f64) -> f64 {
    let turns = azimuth / FRAC_PI_2;
    let next = if step < 0.0 { (turns - 1e-6).ceil() - 1.0 } else { (turns + 1e-6).floor() + 1.0 };
    next * FRAC_PI_2
}

/// The elevation after `elevation` to the side of `step`: level, or straight
/// over or under the part.
fn level(elevation: f64, step: f64) -> f64 {
    if step * elevation < -1e-6 { 0.0 } else { step * FRAC_PI_2 }
}

/// The names of the faces in `faces`, the one that is turned most to the eye first.
fn names(faces: &[Seen]) -> String {
    let mut by_turn: Vec<&Seen> = faces.iter().collect();
    by_turn.sort_by(|a, b| b.turned.total_cmp(&a.turned));
    by_turn.iter().map(|seen| seen.face.name).collect::<Vec<_>>().join(", ")
}

/// The face of `faces` that `at` is on.
fn under(faces: &[Seen], at: Option<Pos2>) -> Option<&Seen> {
    at.and_then(|at| faces.iter().find(|seen| holds(&seen.corners, at)))
}

/// The cube in `rect`. It turns `camera`; the next picture has the new eye.
pub(super) fn show(ui: &mut Ui, rect: Rect, camera: &mut Camera) -> Response {
    let response = ui.interact(rect, egui::Id::unique("sim-cube"), Sense::click_and_drag());
    let before = *camera;
    let mut faces = seen(camera, rect.center());
    if response.clicked() || response.drag_started() {
        response.request_focus();
    }
    // A click on a face looks at that face. The space bar and the Enter key
    // have no place on the cube: they look at the face that is turned most
    // to the eye.
    let to = if response.clicked_by(PointerButton::Primary) {
        under(&faces, response.interact_pointer_pos())
    } else if response.clicked() {
        faces.iter().max_by(|a, b| a.turned.total_cmp(&b.turned))
    } else {
        None
    };
    if let Some(to) = to {
        camera.look_from(to.face.from.0, to.face.from.1);
    }
    if response.dragged() {
        let drag = response.drag_delta();
        camera.orbit(-0.01 * f64::from(drag.x), 0.01 * f64::from(drag.y));
    }
    if response.has_focus() {
        // Else egui moves the focus away on an arrow key. Tab still leaves.
        let arrows = egui::EventFilter { horizontal_arrows: true, vertical_arrows: true, ..Default::default() };
        ui.memory_mut(|m| m.set_focus_lock_filter(response.id, arrows));
        let pressed = |key| ui.input(|i| i.key_pressed(key));
        for (key, azimuth, elevation) in [(Key::ArrowLeft, -1.0, 0.0), (Key::ArrowRight, 1.0, 0.0), (Key::ArrowUp, 0.0, 1.0), (Key::ArrowDown, 0.0, -1.0)] {
            if pressed(key) && azimuth != 0.0 {
                camera.look_from(quarter(camera.azimuth, azimuth), camera.elevation);
            } else if pressed(key) {
                camera.look_from(camera.azimuth, level(camera.elevation, elevation));
            }
        }
    }
    if *camera != before {
        // The cube has the new eye in this frame. The picture was drawn
        // before the cube: the next frame gives it the new eye. A drag is
        // motion of the pointer only, which a host can leave without a frame.
        faces = seen(camera, rect.center());
        ui.ctx().request_repaint();
    }
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, format!("View cube: the eye looks at {}", names(&faces))));
    let colours = look::cube(ui.visuals());
    let painter = ui.painter_at(rect);
    let radius = 0.5 * SIZE - 1.0;
    painter.circle(rect.center(), radius, colours.ground, Stroke::new(1.0, colours.rim));
    let hot = under(&faces, response.hover_pos()).map(|seen| seen.face.name);
    for seen in &faces {
        let fill = if hot == Some(seen.face.name) { colours.hover } else { colours.face };
        painter.add(Shape::convex_polygon(seen.corners.to_vec(), fill, Stroke::new(1.0, colours.edge)));
    }
    for seen in faces.iter().filter(|seen| seen.turned > NAMED) {
        // A name that is wider than its face in the view is in part on the
        // ground of the cube, where its ink does not read: such a face has no name.
        let name = painter.layout_no_wrap(seen.face.name.to_owned(), FontId::proportional(10.0), colours.name);
        let place = Rect::from_center_size(seen.middle, name.size());
        if [place.left_top(), place.right_top(), place.right_bottom(), place.left_bottom()].into_iter().all(|corner| holds(&seen.corners, corner)) {
            painter.galley(place.min, name, colours.name);
        }
    }
    if response.has_focus() {
        // So that the keyboard user sees where the keys go.
        painter.circle_stroke(rect.center(), radius, Stroke::new(2.0, ui.visuals().text_color()));
    }
    if hot.is_some() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    response.on_hover_text("Click a face to look at it. Drag to turn the eye. The arrow keys turn the eye to the next face, and the Enter key looks at the nearest face.")
}
