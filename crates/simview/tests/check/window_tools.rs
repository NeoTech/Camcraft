//! #9456: the tool list of the window, in a plain egui context: its place
//! under the listing, its head and rows, the mark at the tool of the
//! playhead, and the scroll of a long list. Run with
//! `cargo test -p camcraft-simview --features window`.
//!
//! Gate map: covers camcraft-simview src/window.rs and src/window/tools.rs.
//!
//! Provenance: our own tests over our own fixtures.

use camcraft_simview::check::report::Report;
use camcraft_simview::viewer::{load, Model};
use camcraft_simview::window::{LEAST_SIZE, Window, look};
use egui::{Event, Id, Key, Pos2, Rect, Shape, Stroke};

use super::playback::loaded;
use super::viewer::args;
use super::window_layout::view;
use super::window_path::{shapes, shapes_with};
use super::window_playback::{button, frame, frame_in, key, open, place, playback, words};
use super::{TOOLS, program, tmp};

/// One tool of the T map, in full.
pub(super) fn full(n: u32) -> String {
    format!("T{n}=10:flute=20:holder=40x50:center-cut")
}

/// T1 and T2, and a program that goes to T2 after the slot.
pub(super) fn two() -> String {
    format!("{},T2=6:flute=20:holder=40x50:center-cut", full(1))
}

pub(super) const TO_T2: &str = "G0 Z10.\nT2 M6\nG43 H2\nG0 X0. Y0. Z10.\n";

pub(super) fn mapped(name: &str, tools: &str, extra: &str) -> Model {
    load(&args(&tmp(name, &program(extra)), tools)).expect("the inputs are good")
}

/// A window on `model`, after its layout is at rest.
pub(super) fn listed(model: Model) -> (egui::Context, Window) {
    let (ctx, mut window) = open(model);
    frame(&ctx, &mut window, Vec::new());
    (ctx, window)
}

pub(super) fn row_id(n: u32) -> Id {
    Id::unique(("sim-tool", n))
}

pub(super) fn row(ctx: &egui::Context, n: u32) -> Rect {
    ctx.read_response(row_id(n)).unwrap_or_else(|| panic!("no row of T{n}")).rect
}

/// The height of the part of the row of T`n` that the list shows.
fn seen(ctx: &egui::Context, n: u32) -> f32 {
    let response = ctx.read_response(row_id(n)).unwrap_or_else(|| panic!("no row of T{n}"));
    response.interact_rect.height().max(0.0)
}

pub(super) fn click(ctx: &egui::Context, window: &mut Window, pos: Pos2) {
    let at = |pressed| Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
    frame(ctx, window, vec![Event::PointerMoved(pos)]);
    frame(ctx, window, vec![at(true)]);
    frame(ctx, window, vec![at(false)]);
    frame(ctx, window, vec![Event::PointerGone]);
}

/// The place of the painted text `text` in the row of T`n`.
fn in_row(ctx: &egui::Context, window: &mut Window, n: u32, text: &str) -> Option<Rect> {
    let painted = frame(ctx, window, Vec::new());
    let row = row(ctx, n);
    painted.into_iter().find(|(t, r)| t == text && row.contains(r.center())).map(|(_, r)| r)
}

#[test]
fn the_list_is_under_the_listing_and_over_the_status_bar() {
    for size in [egui::vec2(1100.0, 750.0), egui::Vec2::from(LEAST_SIZE)] {
        let (ctx, mut window) = listed(loaded("tools-place.nc", &"(x)\n".repeat(200)));
        for _ in 0..3 {
            frame_in(&ctx, &mut window, size, Vec::new());
        }
        let painted = frame_in(&ctx, &mut window, size, Vec::new());
        let head = painted.iter().find(|(t, _)| t == "Tools").expect("the head").1;
        let (view, row) = (view(&ctx), row(&ctx, 1));
        assert!(head.left() >= view.right() && row.left() >= view.right() && row.right() <= size.x, "{size:?}: {head:?} {row:?} {view:?}");
        assert!(head.bottom() <= row.top() && (row.bottom() - view.bottom()).abs() < 2.5, "{size:?}: the list ends at the status bar: {row:?} {view:?}");
        let last = window.drawn_lines().end - 1;
        let line = ctx.read_response(Id::unique(("sim-line", last))).expect("the last line").interact_rect;
        assert!(line.bottom() <= head.top(), "{size:?}: the listing ends over the list: {line:?} {head:?}");
    }
}

#[test]
fn the_head_says_how_many_tools_are_stated_and_how_many_are_not_used() {
    let (ctx, mut window) = listed(mapped("tools-head.nc", &two(), ""));
    let painted = words(&ctx, &mut window);
    assert!(painted.contains("Tools\n") && painted.contains("2 stated, 1 not used\n"), "{painted}");
    let (ctx, mut window) = listed(mapped("tools-head-all.nc", &two(), TO_T2));
    let painted = words(&ctx, &mut window);
    assert!(painted.contains("2 stated\n") && !painted.contains("not used"), "{painted}");
}

#[test]
fn a_row_says_the_number_the_diameter_and_the_end_of_its_tool() {
    let tools = format!("{},T2=6:ball,T30=4.5:probe,T4=8", full(1));
    let (ctx, mut window) = listed(mapped("tools-rows.nc", &tools, ""));
    for (n, number, what) in [(1, "T1", "10 mm flat"), (2, "T2", "6 mm ball  not used"), (30, "T30", "4.5 mm probe  not used"), (4, "T4", "8 mm flat  not used")] {
        let (number, what) = (in_row(&ctx, &mut window, n, number), in_row(&ctx, &mut window, n, what));
        let (Some(number), Some(what)) = (number, what) else { panic!("T{n}: {}", words(&ctx, &mut window)) };
        assert!(number.right() < what.left(), "{number:?} {what:?}");
    }
    // Each name starts in one column, right of the longest number.
    let lefts = [(1, "10 mm flat"), (30, "4.5 mm probe  not used")].map(|(n, t)| in_row(&ctx, &mut window, n, t).expect("a name").left());
    let widest = in_row(&ctx, &mut window, 30, "T30").expect("T30");
    assert!((lefts[0] - lefts[1]).abs() < 0.1 && lefts[0] > widest.right() + 4.0, "{lefts:?} {widest:?}");
    // The rows are in the order of the T numbers.
    let tops = [1, 2, 4, 30].map(|n| row(&ctx, n).top());
    assert!(tops.windows(2).all(|w| w[0] < w[1]), "{tops:?}");
}

#[test]
fn a_name_that_is_too_long_for_the_list_ends_in_it() {
    let tools = format!("{},T123456=123.456:probe", full(1));
    let size = egui::Vec2::from(LEAST_SIZE);
    let (ctx, mut window) = listed(mapped("tools-long.nc", &tools, ""));
    for _ in 0..3 {
        frame_in(&ctx, &mut window, size, Vec::new());
    }
    let painted = frame_in(&ctx, &mut window, size, Vec::new());
    let row = row(&ctx, 123_456);
    let (_, what) = painted.iter().find(|(t, _)| t == "123.456 mm probe  not used").expect("the name");
    assert!(row.width() < 260.0 && what.right() <= row.right() && what.height() < row.height(), "{what:?} {row:?}");
}

/// The strokes of the shapes that are the rect `at`.
fn frames(all: &[Shape], at: Rect) -> Vec<Stroke> {
    all.iter()
        .filter_map(|s| match s {
            Shape::Rect(r) if r.rect == at && r.stroke.width > 0.0 => Some(r.stroke),
            _ => None,
        })
        .collect()
}

#[test]
fn the_mark_and_the_frame_are_on_the_tool_of_the_playhead_and_move_with_it() {
    let (ctx, mut window) = listed(mapped("tools-mark.nc", &two(), TO_T2));
    let check = |ctx: &egui::Context, window: &mut Window, here: u32, other: u32| {
        let all = shapes(ctx, window);
        let ink = ctx.global_style().visuals.text_color();
        assert_eq!(frames(&all, row(ctx, here)), [Stroke::new(1.0, ink)], "T{here}");
        assert_eq!(frames(&all, row(ctx, other)), [], "T{other}");
        let mark = in_row(ctx, window, here, ">").expect("the mark");
        assert!(mark.right() < in_row(ctx, window, here, &format!("T{here}")).expect("the number").left());
        assert!(in_row(ctx, window, other, ">").is_none(), "T{other}");
    };
    check(&ctx, &mut window, 1, 2);
    for _ in 0..6 {
        button(&ctx, &mut window, "Step forward");
    }
    assert_eq!(playback(&window).tool(), Some(2));
    check(&ctx, &mut window, 2, 1);
}

#[test]
fn a_refused_seed_has_the_list_with_no_tool_of_the_playhead() {
    let (ctx, mut window) = listed(loaded("tools-refused.nc", "G55\nG0 X0. Y0. Z10.\n"));
    assert!(in_row(&ctx, &mut window, 1, "10 mm flat").is_some() && in_row(&ctx, &mut window, 1, ">").is_none());
    let all = shapes(&ctx, &mut window);
    assert_eq!(frames(&all, row(&ctx, 1)), []);
}

#[test]
fn a_row_with_the_focus_has_a_frame_inside_and_a_row_under_the_pointer_a_ground() {
    let (ctx, mut window) = listed(mapped("tools-focus.nc", &two(), ""));
    look::install(&ctx);
    for _ in 0..3 {
        frame(&ctx, &mut window, Vec::new());
    }
    let all = shapes(&ctx, &mut window);
    assert_eq!(frames(&all, row(&ctx, 2).shrink(2.0)), []);
    for _ in 0..60 {
        if ctx.memory(|m| m.focused()) == Some(row_id(2)) {
            break;
        }
        frame(&ctx, &mut window, key(Key::Tab));
    }
    assert_eq!(ctx.memory(|m| m.focused()), Some(row_id(2)));
    let all = shapes(&ctx, &mut window);
    let visuals = ctx.global_style().visuals.clone();
    assert_eq!(frames(&all, row(&ctx, 2).shrink(2.0)), [Stroke::new(2.0, visuals.text_color())]);
    let t = if visuals.dark_mode { solidcraft_theme::Tokens::dark() } else { solidcraft_theme::Tokens::light() };
    let ground = |all: &[Shape], at: Rect| all.iter().any(|s| matches!(s, Shape::Rect(r) if r.rect == at && r.fill == t.hover));
    assert!(!ground(&all, row(&ctx, 2)));
    let over = vec![Event::PointerMoved(row(&ctx, 2).center())];
    shapes_with(&ctx, &mut window, over);
    let all = shapes(&ctx, &mut window);
    assert!(ground(&all, row(&ctx, 2)) && !ground(&all, row(&ctx, 1)));
}

/// `n` tools, and a program that goes to T`to` after the slot with T1.
fn many(name: &str, n: u32, to: u32) -> Model {
    let tools = (1..=n).map(full).collect::<Vec<_>>().join(",");
    mapped(name, &tools, &format!("G0 Z10.\nT{to} M6\nG43 H{to}\nG0 X0. Y0. Z10.\n"))
}

/// Step to the first move of T`to`, and draw until the list is at rest.
fn step_to(ctx: &egui::Context, window: &mut Window, to: u32) {
    for _ in 0..12 {
        if playback(window).tool() == Some(to) {
            break;
        }
        button(ctx, window, "Step forward");
    }
    assert_eq!(playback(window).tool(), Some(to));
    for _ in 0..30 {
        frame(ctx, window, Vec::new());
    }
}

#[test]
fn a_long_list_shows_four_rows_and_brings_the_tool_of_the_playhead_into_view() {
    let (ctx, mut window) = listed(many("tools-many.nc", 6, 6));
    let high = row(&ctx, 1).height();
    let bottom = view(&ctx).bottom();
    assert!((row(&ctx, 1).top() + 4.0 * high - bottom).abs() < 2.5, "four rows: {:?} {bottom}", row(&ctx, 1));
    let whole = |ctx: &egui::Context, n| seen(ctx, n) > high - 1.0;
    assert_eq!([1, 2, 3, 4, 5, 6].map(|n| whole(&ctx, n)), [true, true, true, true, false, false]);
    step_to(&ctx, &mut window, 6);
    assert_eq!([1, 2, 3, 4, 5, 6].map(|n| whole(&ctx, n)), [false, false, true, true, true, true]);
}

#[test]
fn the_tool_that_comes_into_view_is_in_the_middle_of_the_list() {
    let (ctx, mut window) = listed(many("tools-middle.nc", 8, 5));
    let high = row(&ctx, 1).height();
    step_to(&ctx, &mut window, 5);
    let middle = view(&ctx).bottom() - 2.0 * high;
    assert!((row(&ctx, 5).center().y - middle).abs() < 2.0, "{:?} {middle}", row(&ctx, 5));
}

#[test]
fn the_user_can_scroll_the_list_while_the_tool_stays() {
    let (ctx, mut window) = listed(many("tools-scroll.nc", 6, 6));
    assert!(seen(&ctx, 6) < 1.0);
    let at = row(&ctx, 2).center();
    let wheel = Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta: egui::vec2(0.0, -500.0), phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Unknown, modifiers: egui::Modifiers::NONE };
    frame(&ctx, &mut window, vec![Event::PointerMoved(at)]);
    frame(&ctx, &mut window, vec![wheel]);
    for _ in 0..60 {
        frame(&ctx, &mut window, Vec::new());
    }
    assert!(seen(&ctx, 6) > row(&ctx, 6).height() - 1.0 && seen(&ctx, 1) < 1.0, "it stays where the user put it");
}

#[test]
fn a_model_with_no_tools_has_no_list() {
    let (ctx, mut window) = open(Model::new("T1 M6\nG0 X1\n", &Report::default()));
    let painted = words(&ctx, &mut window);
    assert!(!painted.contains("Tools") && !painted.contains("stated"), "{painted}");
    // The same window with tools has the head.
    let (ctx, mut window) = listed(mapped("tools-some.nc", TOOLS, ""));
    place(&ctx, &mut window, "Tools");
}

#[test]
fn the_tab_key_brings_a_row_that_is_out_of_view_into_view() {
    let (ctx, mut window) = listed(many("tools-tab.nc", 6, 2));
    for _ in 0..60 {
        if ctx.memory(|m| m.focused()) == Some(row_id(6)) {
            break;
        }
        frame(&ctx, &mut window, key(Key::Tab));
    }
    assert_eq!(ctx.memory(|m| m.focused()), Some(row_id(6)));
    for _ in 0..30 {
        frame(&ctx, &mut window, Vec::new());
    }
    assert!(seen(&ctx, 6) > row(&ctx, 6).height() - 1.0, "{}", seen(&ctx, 6));
}
