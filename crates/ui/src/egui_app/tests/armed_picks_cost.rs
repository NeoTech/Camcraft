//! #8736: what the light under the mouse costs in one frame on the interface
//! plate, with a mouse that rests and one that moves. The times print
//! (`--nocapture`, release for real numbers); no test asserts a time.
//! Gate map: covers ui::interact.
//! Provenance: our own frame-cost law; no vendor material.

use std::time::Instant;

use camcraft_app::commands::{AddTool, ImportModel};
use camcraft_app::operation::OpType;

use super::*;
use crate::egui_app::op_tabs::SEC_GEO;

/// Calls for each number.
const N: usize = 60;

fn plate() -> H {
    let mut sh = ShellUi::fresh();
    let s = &mut sh.state;
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/models/plate/interface_plate_y.step");
    let import = ImportModel::new(&path).expect("interface plate");
    let part = SrcRef::Entity(import.name().to_owned());
    s.history.execute(&s.world, import);
    for (name, kind, cutter) in [("Contour9", OpType::Contour, "EM-0600-4FL"), ("Drill9", OpType::Drill, "DR-0600")] {
        let tool = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == cutter).expect("a tool").1;
        s.history.execute(&s.world, AddTool::new(&s.world, cutter, tool).expect("tool"));
        let params = crate::operations::quick_params(kind.ordinal());
        s.history.execute(&s.world, CreateOperation::new(&s.world, name, cutter, part.clone(), params).expect(name));
    }
    s.doc_version += 1;
    // As in the window, a worker makes the index of the model.
    s.gen_jobs.background = true;
    let mut h = Harness::builder().with_size(Vec2::new(1366.0, 768.0)).build_ui_state(frame, sh);
    h.run_steps(3);
    st(&mut h).pending.push_back(CommandKind::FrameAll);
    h.run_steps(3);
    // The scene asks for the index, as in the window.
    loop {
        drop(world::collect(&h.state().state));
        if !h.state().state.frame_cache.preparing_picks.load(std::sync::atomic::Ordering::Relaxed) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(16));
        h.step();
    }
    h
}

/// Median and slowest call, in microseconds.
fn cost(s: &mut State, at: impl Fn(usize) -> [f32; 2]) -> (f64, f64, usize) {
    let mut lit = 0;
    interact::update_hover(s, at(0), false);
    let mut us: Vec<f64> = (0..N)
        .map(|i| {
            let start = Instant::now();
            interact::update_hover(s, at(i), false);
            let took = start.elapsed().as_secs_f64() * 1e6;
            lit += usize::from(s.hover.is_some());
            took
        })
        .collect();
    let slow = us.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1)).map_or(0, |(i, _)| i);
    println!("   slowest call: {slow}");
    us.sort_by(f64::total_cmp);
    (us[N / 2], us[N - 1], lit)
}

#[test]
fn the_light_on_the_plate_names_its_cost() {
    println!();
    let mut h = plate();
    let ([x0, y0], [x1, y1]) = h.state().state.viewport_rect;
    let (w, t) = (x1 - x0, y1 - y0);
    for (what, name, arm) in [
        ("models", "Contour9", (|s| s.geo_pick = GeoPick::Model) as fn(&mut State)),
        ("faces", "Contour9", |s| s.geo_pick = GeoPick::Face),
        ("edges", "Contour9", |s| s.geo_pick = GeoPick::Edge),
        ("corners", "Contour9", |s| s.geo_pick = GeoPick::Vertex),
        ("boundary", "Contour9", |s| pick_collectors::arm_boundary(s, BoundaryPick::Include)),
        ("protected", "Contour9", |s| pick_collectors::arm_boundary(s, BoundaryPick::DoNotTouch)),
        ("measure", "Contour9", crate::measure_pick::arm),
        ("holes", "Drill9", crate::hole_pick::arm),
        ("points", "Contour9", |s| crate::points_pick::arm(s, "Setup1")),
        ("circle", "Contour9", crate::wcs_circle_pick::arm_circle),
    ] {
        open(&mut h, op(name));
        let s = st(&mut h);
        s.op_tab = SEC_GEO;
        s.op_groups.show_only(s.op_ui.params.kind(), SEC_GEO);
        arm(s);
        s.viewport_hot = true;
        let rest = cost(s, |_| [x0 + 0.5 * w, y0 + 0.5 * t]);
        let (moves, spans) = crate::frame_cost::record(|| cost(s, |i| [x0 + (0.42 + 0.16 * i as f32 / N as f32) * w, y0 + (0.44 + 0.1 * i as f32 / N as f32) * t]));
        println!(
            "LIGHT {what:<10} rest {:>8.1} us (max {:>8.1}, lit {}), moving {:>8.1} us (max {:>8.1}, lit {} of {N})",
            rest.0, rest.1, rest.2, moves.0, moves.1, moves.2
        );
        for span in spans {
            println!("   {} {:.1} us in {} calls", span.name, span.total.as_secs_f64() * 1e6, span.count);
        }
        pick_collectors::activate(s, Collector::Measure);
        crate::measure_pick::disarm(s);
        s.geo_pick = GeoPick::Model;
    }
}
