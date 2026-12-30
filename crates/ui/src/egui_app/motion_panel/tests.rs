//! Native motion-map interactions on generated feeds and live plot bounds.
//! Provenance: egui events on a CamCraft simulation script.
//! Gate map: covers ui::egui_app::motion_panel and ui::play_inspect::map.

use super::*;
use egui::pos2;

#[test]
fn a_stroke_can_pause_inside_a_feed_with_its_points_hidden() {
    use camcraft_app::{
        cl::{Move, MoveKind, Toolpath},
        sim::{Traverse, script},
    };
    use std::sync::Arc;
    let mut path = Toolpath::default();
    path.moves.push(Move::new(MoveKind::Feed, Point3::new(3., 0., 0.), Point3::new(3., 0., 6.), Some(120.)));
    let sc = Arc::new(script([("Bore", &path)], &Traverse::default()));
    let mut cache = map::Cache::default();
    let trace = cache.get(&sc, 0).unwrap();
    let view = View::fit(trace, Plane::Xz, true).unwrap();
    let paint = move |ui: &mut Ui, result: &mut (Pos2, Option<f64>)| {
        let r = ui.available_rect_before_wrap();
        let (hit, clicked) = view.paint(
            ui,
            160.,
            trace,
            sc.at(0.).pos,
            Display { flags: None, hot: Some(0), time: 0., layers: Layers { points: false, ..Layers::default() } },
        );
        result.0 = pos2(r.center().x, r.top().midpoint(ui.min_rect().bottom()));
        if clicked {
            result.1 = destination(hit, clicked, false, sc.total);
        }
    };
    let mut h = egui_kittest::Harness::builder().with_size(vec2(320., 250.)).build_ui_state(paint, (Pos2::ZERO, None));
    h.run_steps(3);
    let pos = h.state().0;
    h.hover_at(pos);
    h.run_steps(2);
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        });
        h.run_steps(2);
    }
    assert_eq!(h.state().1, Some(1.5));
}

#[test]
fn picking_the_middle_dot_reports_its_real_start_and_a_hidden_dot_does_nothing() {
    use camcraft_app::{
        cl::{Move, MoveKind, Toolpath},
        sim::{Traverse, script},
    };
    use std::sync::Arc;
    let mut path = Toolpath::default();
    for n in 0..2 {
        let z = n as f64;
        path.moves.push(Move::new(MoveKind::Feed, Point3::new(3., 0., z), Point3::new(3., 0., z + 1.), Some(60.)));
    }
    let sc = Arc::new(script([("Bore", &path)], &Traverse::default()));
    let mut cache = map::Cache::default();
    let trace = cache.get(&sc, 0).unwrap();
    let view = View::fit(trace, Plane::Xz, true).unwrap();
    let paint = move |ui: &mut Ui, result: &mut (bool, Pos2, Option<f64>)| {
        let r = ui.available_rect_before_wrap();
        result.1 = pos2(r.center().x, r.top() + 80.);
        let (pick, clicked) = view.paint(
            ui,
            160.,
            trace,
            Point3::new(3., 0., 0.),
            Display { flags: None, hot: Some(0), time: 0., layers: Layers { points: result.0, ..Layers::default() } },
        );
        if clicked {
            result.2 = destination(pick, clicked, false, sc.total);
        }
    };
    let mut h = egui_kittest::Harness::builder().with_size(vec2(320., 250.)).build_ui_state(paint, (true, Pos2::ZERO, None));
    h.run_steps(3);
    for points in [true, false] {
        h.state_mut().0 = points;
        h.state_mut().2 = None;
        let pos = h.state().1;
        h.hover_at(pos);
        h.run_steps(2);
        for pressed in [true, false] {
            h.event(egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            });
            h.run_steps(2);
        }
        assert_eq!(h.state().2, points.then_some(1.));
    }
}

#[test]
fn a_move_pick_requires_a_live_cursor_and_a_finite_time_on_the_tape() {
    let p = Pick { move_index: 1, time: 3., distance: 1. };
    assert_eq!(destination(Some(p), true, false, 3.), Some(3.));
    assert_eq!(destination(Some(p), true, true, 5.), None);
    assert_eq!(destination(Some(p), false, false, 5.), None);
    assert_eq!(destination(None, true, false, 5.), None);
    for time in [-1., f64::NAN, f64::INFINITY, 3.0001] {
        assert_eq!(destination(Some(Pick { time, ..p }), true, false, 3.), None);
    }
    let near = Pick { move_index: 9, time: 27., ..p };
    assert!(nearer(Some(p), near, 26.));
    assert!(!nearer(Some(near), p, 26.));
    let after_dwell = Pick { move_index: 11, time: 300., ..p };
    assert!(nearer(Some(after_dwell), p, 12.));
    assert!(!nearer(Some(p), after_dwell, 12.));
}

#[test]
fn clip_before_tessellating_rapids_even_for_a_distant_home() {
    let rect = Rect::from_min_max(pos2(0., 0.), pos2(30., 20.));
    assert_eq!(clip(rect, pos2(-1000000., 10.), pos2(20., 10.)), Some([pos2(0., 10.), pos2(20., 10.)]));
    assert_eq!(clip(rect, pos2(-5., 22.), pos2(40., 22.)), None);
    assert_eq!(clip(rect, pos2(f32::NAN, 10.), pos2(10., 3.)), None);
}


#[test]
fn a_distant_rapid_uses_time_along_the_original_stroke_not_the_clip() {
    let area = Rect::from_min_max(pos2(0., 0.), pos2(100., 100.));
    let line = map::Line {
        index: 17, from: Point3::ZERO, to: Point3::new(0., 0., 1000.), rapid: true,
        start: Some(5.), last: true, connection: false, t0: 5., t1: 15.,
    };
    let panel = Display { flags: None, hot: None, time: 11., layers: Layers::default() };
    let mut aim = Candidates::default();
    let a = pos2(-900., 50.);
    let b = pos2(100., 50.);
    aim.add(&line, a, b, pos2(50., 52.), area, &panel);
    let pick = aim.best().unwrap();
    assert!((pick.time - 14.5).abs() < 1e-6);
    assert_eq!(pick.move_index, line.index);
    for p in [pos2(50., 70.), pos2(120., 50.)] {
        let mut miss = Candidates::default();
        miss.add(&line, a, b, p, area, &panel);
        assert!(miss.best().is_none());
    }
}

#[test]
fn overlapping_strokes_prefer_nearby_times_and_honor_the_shared_start() {
    let area = Rect::from_min_max(pos2(0., 0.), pos2(100., 100.));
    let line = map::Line {
        index: 4, from: Point3::ZERO, to: Point3::new(0., 0., 50.), rapid: false,
        start: Some(0.), last: true, connection: false, t0: 0., t1: 8.,
    };
    let back = map::Line { index: 5, t0: 8., t1: 10., start: Some(8.), from: line.to, to: line.from, ..line };
    let a = pos2(10., 50.);
    let b = pos2(90., 50.);
    let pick = |mouse: Pos2, time: f64| {
        let mut aims = Candidates::default();
        let panel = Display { flags: None, hot: None, time, layers: Layers::default() };
        aims.add(&back, b, a, mouse, area, &panel);
        aims.add(&line, a, b, mouse, area, &panel);
        aims.best().map(|x| (x.move_index, x.time))
    };
    assert_eq!(pick(pos2(30., 50.), 1.), Some((4, 2.)));
    assert_eq!(pick(pos2(30., 50.), 9.), Some((5, 9.5)));
    assert_eq!(pick(b, 7.), Some((5, 8.)));
    let mut flat = Candidates::default();
    flat.add(&line, a, a, a, area, &Display { flags: None, hot: None, time: 3., layers: Layers { points: false, ..Layers::default() } });
    assert!(flat.best().is_none());
}
