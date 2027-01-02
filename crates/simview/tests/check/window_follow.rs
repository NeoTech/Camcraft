//! #9456: the path of the tool over the 3D picture follows the playhead and
//! the eye, in a plain egui context: while the program plays, at each step
//! of a drag, after a turn of the eye, and in a window of another size.
//! Run with `cargo test -p camcraft-simview --features window`.
//!
//! Gate map: covers camcraft-simview src/window/scene.rs and src/window/scene/path.rs.
//!
//! Provenance: our own tests over our own fixtures.

use std::time::Duration;

use camcraft_simview::playback::Stage;
use camcraft_simview::window::Window;
use egui::{Event, PointerButton, Pos2, RawInput, Rect};

use super::playback::loaded;
use super::window_layout::view;
use super::window_path::{SIZE, lines, near, seen, shapes_in, shapes_of, shapes_with};
use super::window_playback::{button, drawn, frame_in, open, playback};

/// Frames of a window of `size` points, until the full picture that is shown
/// is of the eye of the view and has the shape of the view.
fn settled(ctx: &egui::Context, window: &mut Window, size: egui::Vec2) {
    for _ in 0..6000 {
        frame_in(ctx, window, size, Vec::new());
        let rect = view(ctx);
        let fits = |w: u32, h: u32| (w as f32 / h as f32 - rect.width() / rect.height()).abs() < 0.02;
        if window.picture().is_some_and(|p| Some(p.camera) == window.camera() && p.w > 400 && fits(p.w, p.h)) {
            // egui gives the place of the view of the frame before the last one.
            frame_in(ctx, window, size, Vec::new());
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("no picture of the eye {:?} in {:?}", window.camera(), view(ctx));
}

/// A window on the slot program, with the playhead on the slot.
fn on_the_slot(name: &str) -> (egui::Context, Window) {
    let (ctx, mut window) = open(loaded(name, ""));
    for _ in 0..3 {
        button(&ctx, &mut window, "Step forward");
    }
    drawn(&ctx, &mut window, 3);
    (ctx, window)
}

/// The two ends of the line in hand in a frame of a window of `size` points.
/// The line is the slot: where the eye of the picture that is shown has its ends.
fn slot(ctx: &egui::Context, window: &mut Window, size: egui::Vec2) -> [Pos2; 2] {
    let all = lines(&shapes_in(ctx, window, size, Vec::new()));
    let line = all.iter().find(|line| line.stage == Stage::Now).expect("the slot");
    let ends = [[-30.0, 0.0, -2.0], [30.0, 0.0, -2.0]].map(|p| seen(ctx, window, p));
    assert!(line.points.len() == 2 && near(line.points[0], ends[0]) && near(line.points[1], ends[1]), "{size:?}: {:?} is not {ends:?}", line.points);
    [line.points[0], line.points[1]]
}

#[test]
fn the_path_follows_the_eye_and_the_size_of_the_view() {
    let (ctx, mut window) = on_the_slot("path-follows.nc");
    let first = slot(&ctx, &mut window, SIZE);
    // From over the part the slot is level, and not where it was.
    button(&ctx, &mut window, "Top");
    settled(&ctx, &mut window, SIZE);
    let from_top = slot(&ctx, &mut window, SIZE);
    assert!(!near(from_top[0], first[0]) && (from_top[0].y - from_top[1].y).abs() < 0.5, "{from_top:?} was {first:?}");
    // In a smaller window the picture has another place and another size, and the path with it.
    let small = egui::vec2(900.0, 708.0);
    settled(&ctx, &mut window, small);
    let in_small = slot(&ctx, &mut window, small);
    assert!(!near(in_small[0], from_top[0]) && !near(in_small[1], from_top[1]), "{in_small:?} was {from_top:?}");
}

#[test]
fn the_path_follows_the_playhead_while_the_program_plays() {
    // Three feeds along the slot after it. With the slot they are the moves 4
    // to 7 of the program, and each is a line of its own while it is in hand.
    let (ctx, mut window) = open(loaded("path-plays.nc", "G1 X0.\nG1 X-30.\nG1 X20.\n"));
    drawn(&ctx, &mut window, 0);
    button(&ctx, &mut window, "Play");
    // The clock of the test: the playhead goes 10 mm in each tick, and the
    // clock stands until the picture of that place is shown. The pictures of
    // a playback are of one size: only the playhead says that the path is another.
    let x = [-30.0, 30.0, 0.0, -30.0, 20.0];
    let mut time = ctx.input(|i| i.time);
    let mut hand = Vec::new();
    while playback(&window).transport.playing() {
        time += 0.05;
        let shown = (0..6000).find_map(|_| {
            let input = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, SIZE)), time: Some(time), ..Default::default() };
            let all = shapes_of(&ctx, &mut window, input);
            let (at, frac) = (playback(&window).transport.at(), playback(&window).transport.frac());
            let of_now = window.picture().is_some_and(|p| p.at == at && (p.frac - frac).abs() < 1e-12 && p.w <= 400);
            if !of_now {
                std::thread::sleep(Duration::from_millis(5));
            }
            of_now.then_some((at, all))
        });
        let (at, all) = shown.unwrap_or_else(|| panic!("no picture of the playhead at {}", playback(&window).transport.position()));
        if (3..=6).contains(&at) {
            let now: Vec<_> = lines(&all).into_iter().filter(|line| line.stage == Stage::Now).collect();
            assert!(now.len() == 1 && !now[0].rapid && now[0].points.len() == 2, "move {at}: {now:?}");
            let ends = [x[at - 3], x[at - 2]].map(|x| seen(&ctx, &window, [x, 0.0, -2.0]));
            assert!(near(now[0].points[0], ends[0]) && near(now[0].points[1], ends[1]), "move {at}: {:?} is not {ends:?}", now[0].points);
            if hand.last() != Some(&at) {
                hand.push(at);
            }
        }
    }
    assert_eq!(hand, [3, 4, 5, 6], "each feed was the line in hand in a picture of the playback");
}

#[test]
fn the_path_follows_the_eye_at_each_step_of_a_drag() {
    let (ctx, mut window) = on_the_slot("path-drag.nc");
    let first = slot(&ctx, &mut window, SIZE);
    // A drag from the middle of the picture, in two steps. The button stays down.
    let from = view(&ctx).center();
    let press = Event::PointerButton { pos: from, button: PointerButton::Primary, pressed: true, modifiers: egui::Modifiers::NONE };
    for events in [vec![Event::PointerMoved(from)], vec![press]] {
        shapes_with(&ctx, &mut window, events);
    }
    let mut last = (first, window.camera().expect("an eye"));
    for step in [1.0_f32, 2.0] {
        shapes_with(&ctx, &mut window, vec![Event::PointerMoved(from + egui::vec2(40.0 * step, 0.0))]);
        let eye = window.camera().expect("an eye");
        assert_ne!(eye, last.1, "step {step}: the drag turns the eye");
        // The pictures of a drag are of one size, that of an eye that moves:
        // only the eye says that the path is another.
        let of_eye = (0..6000).any(|_| {
            let of_eye = window.picture().is_some_and(|p| p.camera == eye && p.w <= 400);
            if !of_eye {
                std::thread::sleep(Duration::from_millis(5));
                shapes_with(&ctx, &mut window, Vec::new());
            }
            of_eye
        });
        assert!(of_eye, "step {step}: no picture of the eye {eye:?}");
        let at = slot(&ctx, &mut window, SIZE);
        assert!(!near(at[0], last.0[0]) || !near(at[1], last.0[1]), "step {step}: {at:?} was {:?}", last.0);
        last = (at, eye);
    }
}
