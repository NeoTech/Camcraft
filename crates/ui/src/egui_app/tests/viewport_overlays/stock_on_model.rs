//! A stock whose top lies in the plane of the model's top (after a Face) is
//! drawn in one tint: the two surfaces have other triangles, so without a
//! depth bias each pixel took the one or the other (a patchy top). A stock
//! top some millimetres below the model's top is not drawn over it: the bias
//! is a step of the depth value, a longer distance on a larger part (#8696).
//! Provenance: our own tests over our own renderer; no vendor material.
//! Gate map: covers ui::viewport::pipes.

use egui_wgpu::wgpu;

use camcraft_app::commands::{CreateSetup, ImportModel, SetStock};
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;

use super::*;
use crate::state::DisplayMode;
use crate::viewport::{Camera, View3D};

const SIDE: u32 = 400;
/// Three views: oblique (the first pin's), steep from above, low and from the side.
const VIEWS: [[f64; 3]; 3] = [[-0.6, -0.7, 0.5], [-0.05, -0.1, 1.0], [-0.8, -0.5, 0.3]];
/// The part's width in mm: a small part, a large one, a very large one.
const SIZES: [f64; 3] = [60.0, 600.0, 1800.0];

/// One frame of a block of `size` mm width, `size / 3` high, in a see-through stock whose top is
/// `gap` mm below the block's top, seen toward `view`; `None` for the stock leaves the stock out.
fn frame(size: f64, gap: Option<f64>, view: [f64; 3]) -> (Camera, Vec<[u8; 4]>) {
    let (hx, hy, h, m) = (size / 2.0, size * 25.0 / 60.0, size / 3.0, size / 30.0);
    let mut state = State::new();
    let w = &state.world;
    state.history.execute(w, ImportModel::from_mesh("part", cube(Point3::new(-hx, -hy, 0.0), Point3::new(hx, hy, h))));
    state.history.execute(w, CreateSetup::new(w, None, None).expect("Setup1"));
    if let Some(gap) = gap {
        let at = Location { pos: Point3::new(m / 2.0, m, -m), ..Default::default() };
        let shape = StockShape::Box { dx: size * 71.0 / 60.0, dy: size * 63.0 / 60.0, dz: h - gap + m };
        state.history.execute(w, SetStock::new(w, shape, at).expect("stock"));
    }
    let Some(gpu) = crate::headless_gpu::test_gpu("stock_on_model").unwrap_or_else(|e| panic!("{e}")) else { return (Camera::default(), Vec::new()) };
    let cam = Camera::frame([0.0, 0.0, h / 2.0], size).toward(view);
    let mut view = View3D::new(&gpu.device, crate::egui_app::shell::VIEW3D_FORMAT, SIDE, SIDE);
    view.set_document(&gpu.device, &gpu.queue, &world::collect(&state).parts);
    let mut enc = gpu.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("stock-on-model") });
    view.render(&gpu.queue, &mut enc, &cam.mvp(1.0), cam.eye_f32(), DisplayMode::Shaded);
    gpu.queue.submit([enc.finish()]);
    let (rgba, ..) = view.snapshot_rgba(&gpu.device, &gpu.queue).expect("readback");
    (cam, rgba.as_chunks::<4>().0.to_vec())
}

/// The 40 x 40 points of the model's top, away from its edges (neighbours have the same light), as
/// pixel indices in a frame.
fn top_points(cam: &Camera, size: f64) -> Vec<(usize, usize)> {
    let (s, h) = (size / 60.0, size / 3.0);
    let at = |x: f64, y: f64| {
        let uv = crate::interact::project_uv(&cam.mvp(1.0), [x * s, y * s, h]).expect("in view").map(|v| (v * SIDE as f32) as usize);
        uv[1] * SIDE as usize + uv[0]
    };
    let mut points = Vec::new();
    for i in 0..40 {
        for j in 0..40 {
            let (x, y) = (-25.0 + f64::from(i) * 1.2, -20.0 + f64::from(j));
            points.push((at(x, y), at(x + 1.2, y)));
        }
    }
    points
}

fn spread(a: [u8; 4], b: [u8; 4]) -> i32 {
    (0..3).map(|k| (i32::from(a[k]) - i32::from(b[k])).abs()).max().unwrap_or(0)
}

/// With the stock top `gap` mm below the model's top: how many of the 1,600 points of the top are
/// tinted (differ from the bare model), and the worst step between two neighbours.
fn read(size: f64, gap: f64, view: [f64; 3]) -> Option<(usize, i32)> {
    let (cam, with) = frame(size, Some(gap), view);
    if with.is_empty() {
        return None;
    }
    let (_, bare) = frame(size, None, view);
    let points = top_points(&cam, size);
    let tinted = points.iter().filter(|(p, _)| spread(with[*p], bare[*p]) > 6).count();
    let worst = points.iter().map(|(p, q)| spread(with[*p], with[*q])).max().unwrap_or(0);
    Some((tinted, worst))
}

/// Stock top in the plane of the model's top, three sizes, three views: one even tint over the
/// whole top (the old pin, now at each distance: a bias too small leaves patches, #8645).
#[test]
fn a_stock_top_on_the_model_top_is_one_even_tint() {
    for size in SIZES {
        for view in VIEWS {
            let Some((tinted, worst)) = read(size, 0.0, view) else { return };
            assert!(worst <= 6, "{size} mm, view {view:?}: the top is patchy, neighbours differ by {worst}/255");
            assert_eq!(tinted, 1600, "{size} mm, view {view:?}: the stock does not cover the whole top ({tinted}/1600)");
        }
    }
}

/// A stock top below the model's top is not drawn over it (#8696). `ON_MODEL` is four steps
/// of the depth value. With `near` = 0.1 mm, one step near depth 1 is about
/// `2^-24 * d^2 / (2 * near)` mm, so four steps are about `1.2e-6 * d^2` mm (`d` is the
/// camera distance, `3.2 * width` in this pin). The reach grows with the square of that
/// distance, and a zoom in makes it smaller. It is not a fixed percent of the width. The
/// slope term adds a part in proportion to the distance. Each gap below is at least twice
/// the constant term at that distance. The 1800 mm row is 90 mm: on Apple Metal a 40 mm gap
/// still covered the top, and 45 mm still tinted the steep view. With the constant at -16
/// on that GPU the 60 mm rows and the 600 mm / 20 mm row stayed bare, the 600 mm / 10 mm
/// row tinted (1,597, 1,600 and 257 of 1,600), and the 1800 mm / 90 mm row still tinted
/// the steep view (23, 1,600 and 0).
#[test]
fn a_stock_top_below_the_model_top_leaves_the_top_bare() {
    for (size, gap) in [(60.0, 2.0), (60.0, 5.0), (600.0, 10.0), (600.0, 20.0), (1800.0, 90.0)] {
        for view in VIEWS {
            let Some((tinted, _)) = read(size, gap, view) else { return };
            assert_eq!(tinted, 0, "{size} mm part, stock top {gap} mm below, view {view:?}: {tinted}/1600 points of the top are tinted");
        }
    }
}
