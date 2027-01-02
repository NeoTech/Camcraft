//! #9456: the pop-up of a tool, in a plain egui context: how it opens and
//! closes, where the keys go, and the sizes that it shows. Run with
//! `cargo test -p camcraft-simview --features window`.
//!
//! Gate map: covers camcraft-simview src/window.rs, src/window/tools.rs and
//! src/window/tools/popup.rs.
//!
//! Provenance: our own tests over our own fixtures.

use camcraft_simview::window::{LEAST_SIZE, Window};
use egui::{Event, Key, PointerButton, Pos2, Rect, Shape, Stroke};

use super::playback::loaded;
use super::window_path::shapes;
use super::window_playback::{button, frame, frame_in, key, place, playback, words};
use super::window_tools::{TO_T2, click, full, listed, mapped, row, row_id, two};

/// Frames until the pop-up is at rest.
pub(super) fn settle(ctx: &egui::Context, window: &mut Window) {
    for _ in 0..10 {
        frame(ctx, window, Vec::new());
    }
}

/// Open the pop-up of T`n` with a click on its row.
pub(super) fn open_tool(ctx: &egui::Context, window: &mut Window, n: u32) {
    let at = row(ctx, n).center();
    click(ctx, window, at);
    settle(ctx, window);
}

fn is_open(ctx: &egui::Context, window: &mut Window, n: u32) -> bool {
    frame(ctx, window, Vec::new()).iter().any(|(t, _)| *t == format!("Tool T{n}"))
}

/// The texts of the pop-up of T`n`: its heading and each text painted after it.
fn popup(painted: Vec<(String, Rect)>, n: u32) -> Vec<(String, Rect)> {
    let head = painted.iter().position(|(t, _)| *t == format!("Tool T{n}")).unwrap_or_else(|| panic!("no pop-up of T{n}: {painted:?}"));
    painted[head..].to_vec()
}

/// Each size of the pop-up of T`n`: its name and its value, from the top down.
fn sizes(ctx: &egui::Context, window: &mut Window, n: u32) -> Vec<(String, String)> {
    const NAMES: [&str; 9] = ["Diameter", "End", "Probe", "Flute length", "Shank", "Holder", "Whole length", "Centre cutting", "In the program"];
    let painted = popup(frame(ctx, window, Vec::new()), n);
    let mut names: Vec<&(String, Rect)> = painted.iter().filter(|(t, _)| NAMES.contains(&t.as_str())).collect();
    names.sort_by(|a, b| a.1.top().total_cmp(&b.1.top()));
    names
        .into_iter()
        .map(|(name, at)| {
            let beside = |r: &Rect| (r.center().y - at.center().y).abs() < 3.0 && r.left() > at.right() && r.left() < at.left() + 200.0;
            let value = painted.iter().find(|(_, r)| beside(r)).unwrap_or_else(|| panic!("{name} has no value: {painted:?}"));
            (name.clone(), value.0.clone())
        })
        .collect()
}

fn pairs(list: &[(&str, &str)]) -> Vec<(String, String)> {
    list.iter().map(|(a, b)| ((*a).to_owned(), (*b).to_owned())).collect()
}

#[test]
fn a_click_on_a_row_opens_the_pop_up_and_pauses_the_playback() {
    let (ctx, mut window) = listed(loaded("popup-click.nc", ""));
    assert!(!is_open(&ctx, &mut window, 1));
    button(&ctx, &mut window, "x1");
    button(&ctx, &mut window, "Play");
    assert!(playback(&window).transport.playing());
    open_tool(&ctx, &mut window, 1);
    assert!(is_open(&ctx, &mut window, 1));
    assert!(!playback(&window).transport.playing());
    let at = playback(&window).transport.position();
    settle(&ctx, &mut window);
    assert_eq!(playback(&window).transport.position(), at);
    let painted = words(&ctx, &mut window);
    for want in ["10 mm flat", "These are the sizes that the checks read.", "To change a tool, state it again with --tools or in the job", "Close"] {
        assert!(painted.contains(want), "{want:?}:\n{painted}");
    }
}

#[test]
fn the_enter_key_and_the_space_bar_on_a_row_open_its_pop_up() {
    for open_with in [Key::Enter, Key::Space] {
        let (ctx, mut window) = listed(mapped("popup-keys.nc", &two(), ""));
        for _ in 0..60 {
            if ctx.memory(|m| m.focused()) == Some(row_id(2)) {
                break;
            }
            frame(&ctx, &mut window, key(Key::Tab));
        }
        assert_eq!(ctx.memory(|m| m.focused()), Some(row_id(2)));
        frame(&ctx, &mut window, key(open_with));
        settle(&ctx, &mut window);
        assert!(is_open(&ctx, &mut window, 2), "{open_with:?}");
    }
}

#[test]
fn the_button_the_escape_key_and_a_click_beside_the_pop_up_close_it() {
    let (ctx, mut window) = listed(mapped("popup-close.nc", &two(), ""));
    open_tool(&ctx, &mut window, 2);
    // A click in the pop-up does not close it.
    let inside = place(&ctx, &mut window, "Diameter").center();
    click(&ctx, &mut window, inside);
    settle(&ctx, &mut window);
    assert!(is_open(&ctx, &mut window, 2));
    button(&ctx, &mut window, "Close");
    settle(&ctx, &mut window);
    assert!(!is_open(&ctx, &mut window, 2));
    open_tool(&ctx, &mut window, 2);
    frame(&ctx, &mut window, key(Key::Escape));
    settle(&ctx, &mut window);
    assert!(!is_open(&ctx, &mut window, 2), "Escape");
    open_tool(&ctx, &mut window, 2);
    click(&ctx, &mut window, Pos2::new(20.0, 400.0));
    settle(&ctx, &mut window);
    assert!(!is_open(&ctx, &mut window, 2), "a click beside it");
}

#[test]
fn the_keys_go_to_close_at_the_opening_and_back_to_the_row_after_the_closing() {
    let (ctx, mut window) = listed(mapped("popup-focus.nc", &two(), ""));
    for close_with in [Key::Enter, Key::Escape] {
        open_tool(&ctx, &mut window, 2);
        let focused = ctx.memory(|m| m.focused()).expect("a focus");
        let button = ctx.read_response(focused).expect("the focused widget").rect;
        let word = place(&ctx, &mut window, "Close");
        assert!(button.contains_rect(word) && button.height() < 40.0, "{button:?} {word:?}");
        let ring = Stroke::new(2.0, ctx.global_style().visuals.text_color());
        assert!(shapes(&ctx, &mut window).iter().any(|s| matches!(s, Shape::Rect(r) if r.rect == button && r.stroke == ring)), "the focus shows");
        frame(&ctx, &mut window, key(close_with));
        settle(&ctx, &mut window);
        assert!(!is_open(&ctx, &mut window, 2), "{close_with:?}");
        assert_eq!(ctx.memory(|m| m.focused()), Some(row_id(2)), "{close_with:?}");
    }
    // The keys go on from the row: a Tab leaves it, and it is not taken back.
    frame(&ctx, &mut window, key(Key::Tab));
    settle(&ctx, &mut window);
    assert_ne!(ctx.memory(|m| m.focused()), Some(row_id(2)));
}

#[test]
fn the_pop_up_of_a_tool_that_is_stated_in_full_shows_each_size() {
    let (ctx, mut window) = listed(mapped("popup-full.nc", "T1=10:flat:flute=20:holder=40x50:center-cut", ""));
    open_tool(&ctx, &mut window, 1);
    let want = pairs(&[
        ("Diameter", "10 mm"),
        ("End", "flat"),
        ("Flute length", "20 mm"),
        ("Shank", "none stated"),
        ("Holder", "40 x 50 mm"),
        ("Whole length", "70 mm"),
        ("Centre cutting", "yes"),
        ("In the program", "lines 8 to 12, 5 moves"),
    ]);
    assert_eq!(sizes(&ctx, &mut window, 1), want);
}

#[test]
fn the_pop_up_says_what_a_tool_does_not_state() {
    let (ctx, mut window) = listed(mapped("popup-bare.nc", &format!("{},T2=6", full(1)), ""));
    open_tool(&ctx, &mut window, 2);
    let want = pairs(&[
        ("Diameter", "6 mm"),
        ("End", "not stated, cut as flat"),
        ("Flute length", "not stated"),
        ("Shank", "none stated"),
        ("Holder", "not stated"),
        ("Whole length", "not known"),
        ("Centre cutting", "not stated"),
        ("In the program", "not used"),
    ]);
    assert_eq!(sizes(&ctx, &mut window, 2), want);
}

#[test]
fn the_pop_up_shows_a_shank_a_ball_a_probe_and_the_one_line_of_a_tool() {
    let tools = format!("{},T2=6.5:ball:flute=20:shank=5x12.25:holder=40x50:no-center-cut,T3=4:probe,T4=5:ball:probe", full(1));
    let (ctx, mut window) = listed(mapped("popup-kinds.nc", &tools, "G0 Z10.\nT2 M6\nG43 H2\nG0 X0. Y0. Z10.\nT1 M6\nG43 H1\n"));
    open_tool(&ctx, &mut window, 2);
    let got = sizes(&ctx, &mut window, 2);
    let want = pairs(&[
        ("Diameter", "6.5 mm"),
        ("End", "ball"),
        ("Flute length", "20 mm"),
        ("Shank", "5 x 12.25 mm"),
        ("Holder", "40 x 50 mm"),
        ("Whole length", "82.25 mm"),
        ("Centre cutting", "no"),
        ("In the program", "line 15, 1 move"),
    ]);
    assert_eq!(got, want);
    frame(&ctx, &mut window, key(Key::Escape));
    settle(&ctx, &mut window);
    open_tool(&ctx, &mut window, 3);
    let got = sizes(&ctx, &mut window, 3);
    // A probe that states no end is not a flat end: it cuts nothing.
    assert_eq!(got[..3], pairs(&[("Diameter", "4 mm"), ("Probe", "yes"), ("Flute length", "not stated")])[..]);
    assert_eq!(got.len(), 8);
    frame(&ctx, &mut window, key(Key::Escape));
    settle(&ctx, &mut window);
    // One with a ball has the two.
    open_tool(&ctx, &mut window, 4);
    let got = sizes(&ctx, &mut window, 4);
    assert_eq!(got[..3], pairs(&[("Diameter", "5 mm"), ("End", "ball"), ("Probe", "yes")])[..]);
    assert_eq!(got.len(), 9);
}

#[test]
fn the_pop_up_fits_in_the_least_window() {
    let size = egui::Vec2::from(LEAST_SIZE);
    let (ctx, mut window) = listed(mapped("popup-least.nc", &format!("{},T3=4:probe", two()), TO_T2));
    for _ in 0..3 {
        frame_in(&ctx, &mut window, size, Vec::new());
    }
    let at = row(&ctx, 3).center();
    let button = |pressed| Event::PointerButton { pos: at, button: PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
    for events in [vec![Event::PointerMoved(at)], vec![button(true)], vec![button(false)], vec![Event::PointerGone]] {
        frame_in(&ctx, &mut window, size, events);
    }
    for _ in 0..10 {
        frame_in(&ctx, &mut window, size, Vec::new());
    }
    let painted = popup(frame_in(&ctx, &mut window, size, Vec::new()), 3);
    let screen = Rect::from_min_size(Pos2::ZERO, size);
    assert!(painted.iter().any(|(t, _)| t == "Close"), "{painted:?}");
    for (text, at) in &painted {
        assert!(screen.contains_rect(*at), "{text:?} at {at:?} is not in {screen:?}");
    }
}
