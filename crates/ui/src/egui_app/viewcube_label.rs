//! The view cube's face labels, printed on their faces (#5425).
//!
//! Provenance: a texture-mapped text quad - the label laid out flat,
//! then each glyph vertex carried through the map from the label's box
//! to the face's projected box (bilinear in the box's corners, exact
//! for the cube's orthographic parallelograms) - written from the
//! standard texture-mapping practice of computer-graphics textbooks,
//! no vendor material.
//!
//! The label turns, tilts and foreshortens with its face like print on
//! a real cube. A face that points away draws no label, and a label
//! that draws smaller than a `MIN_LABEL_PX`-tall copy of itself, in
//! height or in width, is not drawn: nobody reads a two-pixel smear.

use super::{FACES, point_screen, Hud};
use crate::viewport::Camera;

/// Smallest drawn height of a label, in screen points. A label also
/// needs the width of a copy of itself at this height: a face turned
/// edge-on squeezes its letters before it flattens them.
pub(crate) const MIN_LABEL_PX: f32 = 5.0;

/// Widest label, in cube units (a face spans 2): a long word shrinks to
/// fit the face instead of running off it.
const MAX_LABEL_W: f64 = 1.7;

/// The reading frame of each face, one row per `FACES` entry: the cube
/// direction a label reads along (right) and its up. right x up is the
/// face's outward normal, so the print is never mirrored seen from
/// outside. The four side faces read upright with Z up. TOP reads with
/// FRONT above it, so it reads upright from the default view (#5495:
/// the eye is at +X +Y +Z, where world +Y points down the screen); BOT
/// reads with FRONT above it too, the plan view's mirror.
const READ: [([f64; 3], [f64; 3]); 6] = [
    ([-1.0, 0.0, 0.0], [0.0, -1.0, 0.0]), // TOP
    ([1.0, 0.0, 0.0], [0.0, -1.0, 0.0]), // BOT
    ([0.0, 1.0, 0.0], [0.0, 0.0, 1.0]),  // RIGHT
    ([0.0, -1.0, 0.0], [0.0, 0.0, 1.0]), // LEFT
    ([-1.0, 0.0, 0.0], [0.0, 0.0, 1.0]), // BACK
    ([1.0, 0.0, 0.0], [0.0, 0.0, 1.0]),  // FRONT
];

/// The screen images of face `face`'s label box - half-width `hw` and
/// half-height `hh` in cube units, centred on the face - in the order
/// top-left, top-right, bottom-right, bottom-left of the print. None
/// for a face that points away or is out of range, and for a box that
/// draws under `MIN_LABEL_PX` tall or under that height's share of its
/// width.
#[must_use]
pub(crate) fn label_quad(
    cam: &Camera,
    h: &Hud,
    face: usize,
    hw: f64,
    hh: f64,
) -> Option<[egui::Pos2; 4]> {
    let ((n, _), (u, v)) = (FACES.get(face)?, READ.get(face)?);
    let (_, _, (fx, fy, fz)) = cam.view_basis();
    if n[0] * fx + n[1] * fy + n[2] * fz >= 0.0 {
        return None; // back face (or exactly edge-on)
    }
    let at = |a: f64, b: f64| {
        point_screen(
            cam,
            h,
            [
                n[0] + u[0] * a + v[0] * b,
                n[1] + u[1] * a + v[1] * b,
                n[2] + u[2] * a + v[2] * b,
            ],
        )
    };
    let q = [at(-hw, hh), at(hw, hh), at(hw, -hh), at(-hw, -hh)];
    let aspect = if hh > 0.0 { (hw / hh) as f32 } else { 0.0 };
    let readable = drawn_height(&q) >= MIN_LABEL_PX && drawn_width(&q) >= MIN_LABEL_PX * aspect;
    readable.then_some(q)
}

/// The drawn height of the print: the parallelogram's altitude across
/// its reading direction (top edge `q[0]..q[1]`). Zero for a degenerate box.
#[must_use]
pub(crate) fn drawn_height(q: &[egui::Pos2; 4]) -> f32 {
    altitude(q[1] - q[0], q[3] - q[0])
}

/// The drawn width of the print: the altitude across its up (left edge
/// `q[0]..q[3]`). Zero for a degenerate box.
#[must_use]
pub(crate) fn drawn_width(q: &[egui::Pos2; 4]) -> f32 {
    altitude(q[3] - q[0], q[1] - q[0])
}

/// The altitude of the parallelogram on `a` and `b`, measured across `a`.
fn altitude(a: egui::Vec2, b: egui::Vec2) -> f32 {
    let area = (a.x * b.y - a.y * b.x).abs();
    let base = a.length();
    if base <= f32::EPSILON || !area.is_finite() {
        return 0.0;
    }
    area / base
}

/// The galley's glyphs carried onto `quad` (top-left, top-right,
/// bottom-right, bottom-left of the print): one font-texture mesh.
/// `tex` is the font atlas size, which turns the galley's texel UVs into
/// the normalized UVs a mesh carries.
#[must_use]
pub(crate) fn label_mesh(
    galley: &egui::Galley,
    quad: [egui::Pos2; 4],
    tex: [usize; 2],
) -> egui::Mesh {
    let mut mesh = egui::Mesh::default();
    let r = galley.rect;
    if r.width() <= f32::EPSILON || r.height() <= f32::EPSILON || tex[0] == 0 || tex[1] == 0 {
        return mesh;
    }
    let norm = egui::vec2(1.0 / tex[0] as f32, 1.0 / tex[1] as f32);
    let map = |p: egui::Pos2| {
        let a = (p.x - r.min.x) / r.width();
        let b = (p.y - r.min.y) / r.height();
        let top = quad[0] + (quad[1] - quad[0]) * a;
        let bottom = quad[3] + (quad[2] - quad[3]) * a;
        top + (bottom - top) * b
    };
    for row in &galley.rows {
        let off = row.pos.to_vec2();
        let base = u32::try_from(mesh.vertices.len()).unwrap_or(u32::MAX);
        let src = &row.visuals.mesh;
        mesh.indices
            .extend(src.indices.iter().map(|i| i.saturating_add(base)));
        mesh.vertices.extend(src.vertices.iter().map(|v| egui::epaint::Vertex {
            pos: map(v.pos + off),
            uv: egui::pos2(v.uv.x * norm.x, v.uv.y * norm.y),
            color: v.color,
        }));
    }
    mesh
}

/// Print face `face`'s label on it: lay `text` out flat in `font` and
/// `ink`, fit its box to the face, and paint the glyphs through the
/// face's projected box. Draws nothing for a face that points away or
/// reads thinner than `MIN_LABEL_PX`.
pub(crate) fn draw(
    ui: &egui::Ui,
    h: &Hud,
    cam: &Camera,
    face: usize,
    text: &str,
    font: egui::FontId,
    ink: egui::Color32,
) {
    let (_, scale) = h.frame();
    let galley = ui.painter().layout_no_wrap(text.to_owned(), font, ink);
    let size = galley.rect.size();
    if scale <= 0.0 || size.x <= 0.0 || size.y <= 0.0 {
        return;
    }
    // Cube units per galley point: the print's natural size seen face-on,
    // shrunk only when the word is wider than the face allows.
    let s = (1.0 / f64::from(scale)).min(MAX_LABEL_W / f64::from(size.x));
    let (hw, hh) = (f64::from(size.x) * s * 0.5, f64::from(size.y) * s * 0.5);
    if let Some(q) = label_quad(cam, h, face, hw, hh) {
        let tex = ui.ctx().fonts(|f| f.font_image_size());
        put(ui, label_mesh(&galley, q, tex), text, q);
    }
}

/// Paint a label's mesh and, in tests, record it as printed. An empty
/// mesh paints nothing, so it is not a printed label.
fn put(ui: &egui::Ui, mesh: egui::Mesh, text: &str, q: [egui::Pos2; 4]) {
    if mesh.vertices.is_empty() {
        return;
    }
    ui.painter().add(egui::Shape::mesh(mesh));
    #[cfg(test)]
    ui.ctx().data_mut(|d| {
        d.get_temp_mut_or_default::<Printed>(printed_id())
            .push((text.to_owned(), q[0] + (q[2] - q[0]) * 0.5));
    });
    #[cfg(not(test))]
    let _ = (text, q);
}

/// Test seam: the labels the last cube draw printed, each with the
/// centre of its drawn box. A mesh carries no text, so the structural
/// tests read these beside the painted texts.
#[cfg(test)]
type Printed = Vec<(String, egui::Pos2)>;

#[cfg(test)]
fn printed_id() -> egui::Id {
    egui::Id::unique("viewcube_label_printed")
}

/// The labels the last cube draw printed (test seam).
#[cfg(test)]
#[must_use]
pub(crate) fn printed(ctx: &egui::Context) -> Printed {
    ctx.data(|d| d.get_temp::<Printed>(printed_id())).unwrap_or_default()
}

/// Forget the last draw's labels before a new draw (test seam).
#[cfg(test)]
pub(crate) fn forget(ctx: &egui::Context) {
    ctx.data_mut(|d| d.remove::<Printed>(printed_id()));
}

#[cfg(test)]
#[path = "viewcube_label_tests.rs"]
mod tests;
