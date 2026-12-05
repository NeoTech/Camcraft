//! #5425 pinning: the view cube's face labels are printed on their
//! faces - the label's drawn outline is the face's own projection of the
//! label box, so it turns, tilts and foreshortens with the face, reads
//! unmirrored from outside, and a face that points away or reads thinner
//! than the minimum draws none.
//! Provenance: our own tests over our own cube geometry.

use super::{MIN_LABEL_PX, drawn_height, drawn_width, forget, label_mesh, label_quad, printed, put};
use crate::egui_app::viewcube::Hud;
use crate::viewport::Camera;

const TOP: usize = 0;
const RIGHT: usize = 2;
const BACK: usize = 4;
const FRONT: usize = 5;
/// A label box of the size a five-letter word prints at, in cube units.
const HW: f64 = 0.6;
const HH: f64 = 0.2;

fn hud() -> Hud {
    Hud::new(egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(900.0, 640.0)))
        .expect("a 900 x 640 pane has room for the furniture")
}

/// The camera that looks at the face with outward normal `n`.
fn facing(n: [f64; 3]) -> Camera {
    Camera::default().toward(n)
}

fn quad(cam: &Camera, face: usize) -> [egui::Pos2; 4] {
    label_quad(cam, &hud(), face, HW, HH).expect("the label draws")
}

fn close(a: f32, b: f32, tol: f32) -> bool {
    (a - b).abs() <= tol
}

#[test]
fn a_quarter_turn_about_the_view_axis_turns_the_label_a_quarter_turn() {
    // Looking straight down, a quarter turn of yaw is a quarter turn of
    // the view about its own axis.
    let top = facing([0.0, 0.0, 1.0]);
    let turned = top.oriented(top.yaw + std::f64::consts::FRAC_PI_2, top.pitch);
    let (a, b) = (quad(&top, TOP), quad(&turned, TOP));
    let (ra, rb) = (a[1] - a[0], b[1] - b[0]);
    assert!(close(ra.length(), rb.length(), 1e-3), "the turn keeps the label's size");
    // Perpendicular reading directions, same handedness of the print.
    assert!(ra.dot(rb).abs() <= 1e-3 * ra.length() * rb.length(), "{ra:?} vs {rb:?}");
    let cross = |q: &[egui::Pos2; 4]| {
        let (u, v) = (q[1] - q[0], q[3] - q[0]);
        u.x * v.y - u.y * v.x
    };
    assert!(cross(&a) > 0.0 && cross(&b) > 0.0, "the print stays unmirrored");
    // Each corner of the drawn outline is the turned corner: rotate the
    // first outline a quarter turn about the cube centre and it lands
    // on the second (either sense of the turn).
    let c = hud().disc.center();
    let rot = |p: egui::Pos2, s: f32| {
        let d = p - c;
        c + egui::vec2(-s * d.y, s * d.x)
    };
    let lands = |s: f32| (0..4).all(|k| (rot(a[k], s) - b[k]).length() < 1e-2);
    assert!(lands(1.0) || lands(-1.0), "the outline turns with the face: {a:?} -> {b:?}");
}

#[test]
fn a_back_face_draws_no_label() {
    let front = facing([0.0, -1.0, 0.0]);
    assert!(label_quad(&front, &hud(), BACK, HW, HH).is_none(), "BACK points away");
    assert!(label_quad(&front, &hud(), FRONT, HW, HH).is_some(), "FRONT faces the eye");
}

#[test]
fn an_edge_on_face_draws_its_label_edge_on_or_not_at_all() {
    let h = hud();
    let front = facing([0.0, -1.0, 0.0]);
    // TOP seen exactly edge-on from the front: no label.
    assert!(label_quad(&front, &h, TOP, HW, HH).is_none(), "an edge-on face prints nothing");
    // Tilted up a little: TOP draws its label foreshortened along its
    // up, at full width - the face's own foreshortening.
    let face_on = quad(&facing([0.0, 0.0, 1.0]), TOP);
    let pitch = 1.0_f64;
    let glance = front.oriented(front.yaw, pitch);
    let q = quad(&glance, TOP);
    let thin = drawn_height(&q);
    let full = drawn_height(&face_on);
    let want = full * pitch.sin() as f32;
    assert!(close(thin, want, 0.05 * full), "drawn {thin:.2} px, face-on {full:.2} px, want {want:.2}");
    assert!(close((q[1] - q[0]).length(), (face_on[1] - face_on[0]).length(), 1e-2), "full width");
    // Tilted less, the label falls under the minimum and is not drawn.
    let grazing = front.oriented(front.yaw, 0.05);
    assert!(label_quad(&grazing, &h, TOP, HW, HH).is_none(), "under {MIN_LABEL_PX} px");
}

#[test]
fn a_label_squeezed_by_its_face_turning_away_is_not_drawn_though_tall() {
    // From the front, turned a little to the right: RIGHT shows at full
    // height but its letters are squeezed to a sliver - not drawn.
    let h = hud();
    let front = facing([0.0, -1.0, 0.0]);
    let face_on = quad(&facing([1.0, 0.0, 0.0]), RIGHT);
    let width = drawn_width(&face_on);
    let squeezed = front.oriented(front.yaw + 0.15, 0.0);
    assert!(label_quad(&squeezed, &h, RIGHT, HW, HH).is_none(), "a sliver of RIGHT prints nothing");
    // Turned further, the same label draws at a share of its width.
    let turned = front.oriented(front.yaw + 0.7, 0.0);
    let q = quad(&turned, RIGHT);
    let want = width * 0.7_f32.sin();
    assert!(close(drawn_width(&q), want, 0.05 * width), "drawn {:.2}, want {want:.2}", drawn_width(&q));
    assert!(close(drawn_height(&q), drawn_height(&face_on), 1e-2), "full height");
}

#[test]
fn every_label_reads_unmirrored_and_the_sides_read_upright() {
    let normals = [
        [0.0, 0.0, 1.0],
        [0.0, 0.0, -1.0],
        [1.0, 0.0, 0.0],
        [-1.0, 0.0, 0.0],
        [0.0, 1.0, 0.0],
        [0.0, -1.0, 0.0],
    ];
    for (face, n) in normals.into_iter().enumerate() {
        let q = quad(&facing(n), face);
        let (u, v) = (q[1] - q[0], q[3] - q[0]);
        assert!(u.x * v.y - u.y * v.x > 0.0, "face {face} prints mirrored");
        if face >= 2 {
            assert!(u.x > 0.0 && u.y.abs() < 1e-3, "side face {face} reads left to right: {u:?}");
            assert!(v.y > 0.0 && v.x.abs() < 1e-3, "side face {face} reads upright: {v:?}");
        }
    }
}

#[test]
fn the_label_mesh_lands_inside_its_drawn_outline() {
    let ctx = egui::Context::default();
    let mut checked = false;
    let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
        let galley = ui.painter().layout_no_wrap(
            "FRONT".to_owned(),
            egui::FontId::proportional(11.0),
            ui.visuals().text_color(),
        );
        let tex = ui.ctx().fonts(|f| f.font_image_size());
        let cam = facing([0.0, -1.0, 0.0]).oriented(-1.2, 0.4);
        let q = quad(&cam, FRONT);
        let mesh = label_mesh(&galley, q, tex);
        assert!(!mesh.vertices.is_empty(), "the word has glyphs");
        assert_eq!(mesh.texture_id, egui::TextureId::default(), "drawn from the font atlas");
        let outline = egui::Rect::from_points(&q).expand(1.0);
        for v in &mesh.vertices {
            assert!(outline.contains(v.pos), "{:?} outside {outline:?}", v.pos);
            assert!((0.0..=1.0).contains(&v.uv.x) && (0.0..=1.0).contains(&v.uv.y), "normalized uv");
        }
        assert!(mesh.indices.iter().all(|&i| (i as usize) < mesh.vertices.len()));
        checked = true;
    });
    // No renderer takes the font atlas upload here; drop it on purpose.
    out.textures_delta.clear();
    assert!(checked);
}

#[test]
fn an_empty_mesh_records_no_printed_label() {
    let ctx = egui::Context::default();
    let q = quad(&facing([0.0, -1.0, 0.0]), FRONT);
    let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
        forget(ui.ctx());
        put(ui, egui::Mesh::default(), "FRONT", q);
        assert!(printed(ui.ctx()).is_empty(), "nothing was painted, nothing is printed");
        let mut one = egui::Mesh::default();
        one.add_colored_rect(egui::Rect::from_min_size(q[0], egui::vec2(4.0, 4.0)), egui::Color32::WHITE);
        put(ui, one, "FRONT", q);
        assert_eq!(printed(ui.ctx()).len(), 1, "a mesh with vertices is recorded");
    });
    out.textures_delta.clear();
}

#[test]
fn the_disc_is_92_px_across_inside_the_pick_footprint_with_its_own_margins() {
    let pane = egui::Rect::from_min_max(egui::pos2(300.0, 100.0), egui::pos2(1200.0, 700.0));
    let h = Hud::new(pane).expect("room");
    assert!((h.disc.width() - 92.0).abs() < 1e-3 && (h.disc.height() - 92.0).abs() < 1e-3);
    assert!(h.cube.contains(h.disc.min) && h.cube.contains(h.disc.max), "the pick footprint holds the disc");
    let (right, top) = (pane.max.x - h.disc.max.x, h.disc.min.y - pane.min.y);
    assert!((24.0..=31.0).contains(&right), "{right} px from the right edge");
    assert!((16.0..=24.0).contains(&top), "{top} px from the top");
}

#[test]
fn the_cube_corners_stay_inside_the_rim_at_every_snap() {
    let h = hud();
    let (c, r) = (h.disc.center(), h.disc.width() * 0.5);
    let mut dirs = Vec::new();
    for x in [-1.0, 0.0, 1.0] {
        for y in [-1.0, 0.0, 1.0] {
            for z in [-1.0, 0.0, 1.0] {
                let l: f64 = x * x + y * y + z * z;
                if l > 0.0 {
                    let l = l.sqrt();
                    dirs.push([x / l, y / l, z / l]);
                }
            }
        }
    }
    assert_eq!(dirs.len(), 26, "the 26 snaps");
    for d in dirs {
        let cam = facing(d);
        for x in [-1.0, 1.0] {
            for y in [-1.0, 1.0] {
                for z in [-1.0, 1.0] {
                    let p = crate::egui_app::viewcube::point_screen(&cam, &h, [x, y, z]);
                    let dist = (p - c).length();
                    assert!(dist <= 0.8 * r + 0.01, "corner {x},{y},{z} of snap {d:?} is {dist:.1} px out of {r}");
                }
            }
        }
    }
}

#[test]
fn the_top_label_reads_upright_from_the_default_view() {
    // #5495: the eye of the default camera is at +X +Y +Z; the TOP label's
    // up must point up the screen (print "down" = screen down), and the
    // print must stay unmirrored and drawn.
    // A tall box (TOP is foreshortened to about half from this eye).
    let q = label_quad(&Camera::default(), &hud(), TOP, HW, 0.4).expect("the label draws");
    let (u, v) = (q[1] - q[0], q[3] - q[0]);
    assert!(v.y > 0.0, "TOP's down edge points down the screen: {v:?}");
    assert!(u.x * v.y - u.y * v.x > 0.0, "TOP still prints unmirrored");
    // Not upside down: its reading direction does not run right to left
    // more than the turned plan view allows (a quarter turn at most).
    assert!(v.y.abs() > v.x.abs() * 0.5, "TOP is within a quarter turn of upright: {v:?}");
}

#[test]
fn the_default_view_still_prints_only_its_three_front_faces() {
    // The #5434 law holds: back faces draw no label.
    let cam = Camera::default();
    let h = hud();
    for face in [TOP, RIGHT, BACK] {
        assert!(label_quad(&cam, &h, face, HW, 0.4).is_some(), "face {face} faces the eye");
    }
    for face in [1, 3, FRONT] {
        assert!(label_quad(&cam, &h, face, HW, 0.4).is_none(), "face {face} faces away");
    }
}
