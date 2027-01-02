//! #9456: the cards over the 3D view of the window, in a plain egui context:
//! a control keeps its id while another card comes or goes, no card lies on
//! another, high notes scroll, and the window has a ground under its two
//! panes. Run with `cargo test -p camcraft-simview --features window`.
//!
//! Gate map: covers camcraft-simview src/window.rs and src/window.
//!
//! Provenance: our own tests over our own fixtures.

use camcraft_simview::check::report::Kind;
use camcraft_simview::viewer::load;
use camcraft_simview::window::{LEAST_SIZE, Window, look};
use egui::{Color32, Event, Id, Key, PointerButton, Pos2, RawInput, Rect, Shape, Stroke};

use super::indexed_play::TWO_SLOTS;
use super::playback::loaded;
use super::viewer::args;
use super::window_layout::{starts, view};
use super::window_playback::{button, drawn, frame, frame_in, key, open, place, playback, words};
use super::{TOOLS, program, tmp};

/// The size of the window in `frame`.
const SIZE: egui::Vec2 = egui::vec2(1100.0, 750.0);

/// `count` rapids down into the stock, `pitch` mm from each other: two
/// failures of the stock check each, on the lines 14 and 15, 17 and 18, and so on.
pub(super) fn dives(count: u8, pitch: i32) -> String {
    (0..count).map(|i| format!("G0 Z10.\nG0 X{}. Y12.\nG0 Z-5.\n", -30 + pitch * i32::from(i))).collect()
}

/// Draw one frame of a window of `size` points, and give each text that it
/// painted with its place, and with the part of its place that shows.
fn texts(ctx: &egui::Context, window: &mut Window, size: egui::Vec2) -> Vec<(String, Rect, Rect)> {
    fn text(shape: &Shape, clip: Rect, out: &mut Vec<(String, Rect, Rect)>) {
        match shape {
            Shape::Text(t) => {
                let at = t.galley.rect.translate(t.pos.to_vec2());
                out.push((t.galley.text().to_owned(), at, at.intersect(clip)));
            }
            Shape::Vec(v) => v.iter().for_each(|s| text(s, clip, out)),
            _ => {}
        }
    }
    let input = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)), ..Default::default() };
    let mut full = ctx.run_ui(input, |ui| window.draw(ui));
    full.textures_delta.clear();
    let mut out = Vec::new();
    full.shapes.iter().for_each(|s| text(&s.shape, s.clip_rect, &mut out));
    out
}

/// Draw one frame of a window of `size` points, and give each filled rect
/// that it painted with its fill and its stroke, in the order of the paint.
fn rects(ctx: &egui::Context, window: &mut Window, size: egui::Vec2, events: Vec<Event>) -> Vec<(Rect, Color32, Stroke)> {
    fn filled(shape: &Shape, out: &mut Vec<(Rect, Color32, Stroke)>) {
        match shape {
            Shape::Rect(r) if r.fill != Color32::TRANSPARENT => out.push((r.rect, r.fill, r.stroke)),
            Shape::Vec(v) => v.iter().for_each(|s| filled(s, out)),
            _ => {}
        }
    }
    let input = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)), events, ..Default::default() };
    let mut full = ctx.run_ui(input, |ui| window.draw(ui));
    full.textures_delta.clear();
    let mut out = Vec::new();
    full.shapes.iter().for_each(|s| filled(&s.shape, &mut out));
    out
}

/// The view and the frame of each card that a window at rest paints at
/// `size`, and the place of the view cube. The view has a ground of its own;
/// a card has the fill of a panel and the stroke of a window. The cube has
/// no frame: its place is that of its control.
fn cards(ctx: &egui::Context, window: &mut Window, size: egui::Vec2) -> (Rect, Vec<Rect>) {
    for _ in 0..3 {
        frame_in(ctx, window, size, Vec::new());
    }
    let painted = rects(ctx, window, size, Vec::new());
    let visuals = ctx.global_style().visuals.clone();
    let view = painted.iter().find(|(_, fill, _)| *fill == look::view_ground(&visuals)).expect("the ground of the view").0;
    let card = |(rect, fill, stroke): &(Rect, Color32, Stroke)| (*fill == visuals.panel_fill && *stroke == visuals.window_stroke()).then_some(*rect);
    let cube = ctx.read_response(Id::unique("sim-cube")).map(|cube| cube.rect);
    (view, painted.iter().filter_map(card).chain(cube).collect())
}

/// The frame of the card with the id `salt`, in a window at rest. Each card
/// has an id of its own, which no other card changes.
fn card_of(ctx: &egui::Context, salt: &str) -> Rect {
    ctx.read_response(Id::unique(salt)).unwrap_or_else(|| panic!("no card has the id {salt:?}")).rect
}

/// No card lies on another, each is in the view, and each of `ids` is one of them.
fn apart(what: &str, ctx: &egui::Context, view: Rect, cards: &[Rect], ids: &[&str]) {
    for (i, card) in cards.iter().enumerate() {
        assert!(view.contains_rect(*card), "{what}: {card:?} is not in the view {view:?}");
        for other in &cards[i + 1..] {
            assert!(!card.intersects(*other), "{what}: {card:?} lies on {other:?}");
        }
    }
    for id in ids {
        let at = card_of(ctx, id);
        let same = |card: &&Rect| (card.min - at.min).length() < 1.0 && (card.max - at.max).length() < 1.0;
        assert!(cards.iter().filter(same).count() == 1, "{what}: the card {id:?} at {at:?} is not one of {cards:?}");
    }
}

/// Take the focus to the control with the text `label` by the Tab key, and give its id.
fn focus_on(ctx: &egui::Context, window: &mut Window, label: &str) -> Id {
    let at = place(ctx, window, label).center();
    for _ in 0..40 {
        frame(ctx, window, key(Key::Tab));
        // The view has the place of each card inside its own.
        if let Some(id) = ctx.memory(|m| m.focused())
            && id != Id::unique("sim-picture")
            && ctx.read_response(id).is_some_and(|r| r.rect.contains(at))
        {
            return id;
        }
    }
    panic!("the Tab key does not reach {label:?}");
}

#[test]
fn a_control_of_a_card_keeps_the_focus_while_a_note_comes_and_goes() {
    let (ctx, mut window) = open(loaded("cards-focus.nc", ""));
    // At rest: the picture of move 0 is there, and the view has no note.
    drawn(&ctx, &mut window, 0);
    assert!(!words(&ctx, &mut window).contains("Still cutting"));
    let step = focus_on(&ctx, &mut window, "Step forward");
    frame(&ctx, &mut window, key(Key::Space));
    assert_eq!(playback(&window).transport.position(), 1.0, "the key steps");
    // The picture is one move behind now, and the view says so in a card of its own.
    let behind = words(&ctx, &mut window);
    assert!(behind.contains("Still cutting: this picture has 0 of 5 moves, not 1"), "{behind}");
    assert_eq!(ctx.memory(|m| m.focused()), Some(step), "with the note");
    drawn(&ctx, &mut window, 1);
    assert!(!words(&ctx, &mut window).contains("Still cutting"));
    assert_eq!(ctx.memory(|m| m.focused()), Some(step), "after the note");
    frame(&ctx, &mut window, key(Key::Space));
    assert_eq!(playback(&window).transport.position(), 2.0, "the key steps again");
    // A view so narrow that the card of the playhead says where it is on two
    // rows, not on one: the controls over them keep their ids.
    let rows = |painted: &[(String, Rect)]| {
        let at = |part: &str| painted.iter().find(|(t, _)| t.contains(part)).unwrap_or_else(|| panic!("{part:?}: {painted:?}")).1.center().y;
        if (at("Move 3 of 5") - at("mm of path a second")).abs() < 8.0 { 1 } else { 2 }
    };
    assert_eq!(rows(&frame(&ctx, &mut window, Vec::new())), 1);
    let narrow = egui::vec2(520.0, 600.0);
    for _ in 0..3 {
        frame_in(&ctx, &mut window, narrow, Vec::new());
    }
    assert_eq!(rows(&frame_in(&ctx, &mut window, narrow, Vec::new())), 2);
    assert_eq!(ctx.memory(|m| m.focused()), Some(step), "with two rows under the controls");
}

#[test]
fn the_slider_follows_a_drag_while_the_view_says_that_it_still_cuts() {
    let (ctx, mut window) = open(loaded("cards-drag.nc", ""));
    drawn(&ctx, &mut window, 0);
    // The slider fills the room from "Step forward" to "x1".
    let (left, right) = (place(&ctx, &mut window, "Step forward"), place(&ctx, &mut window, "x1"));
    let (from, to) = (Pos2::new(0.5 * (left.right() + right.left()), left.center().y), Pos2::new(right.left() - 30.0, left.center().y));
    let press = |pos, pressed| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
    frame(&ctx, &mut window, vec![Event::PointerMoved(from)]);
    frame(&ctx, &mut window, vec![press(from, true)]);
    let first = playback(&window).transport.position();
    assert!((2.0..3.0).contains(&first), "the press is in the middle: {first}");
    // The picture is two moves behind now: the next frame has the note of the
    // view, and the drag goes on in it.
    let painted: String = frame(&ctx, &mut window, vec![Event::PointerMoved(to)]).into_iter().map(|(t, _)| t + "\n").collect();
    assert!(painted.contains("Still cutting: this picture has 0 of 5 moves"), "{painted}");
    let dragged = playback(&window).transport.position();
    assert!(dragged > 4.0, "the playhead follows the pointer to {to:?}: {dragged}");
    frame(&ctx, &mut window, vec![press(to, false)]);
    assert!(playback(&window).transport.position() > 4.0);
}

#[test]
fn no_card_lies_on_another_from_the_least_size_of_the_window_up() {
    let sizes = [egui::Vec2::from(LEAST_SIZE), egui::vec2(900.0, 708.0), SIZE, egui::vec2(1500.0, 900.0)];
    // The least size is not more than a window has on a screen of 1280 by 720
    // points, under its title bar and over the task bar.
    assert!(sizes[0].x <= 1280.0 && sizes[0].y <= 640.0, "{:?}", sizes[0]);
    // A failed check with more findings than the card shows: the card of
    // the findings is open, and a failure is selected.
    let (ctx, mut window) = open(loaded("cards-sizes.nc", &dives(4, 10)));
    // The look of the program: its fonts set the sizes of the cards.
    look::install(&ctx);
    let fail = window.model().expect("done").findings().iter().position(|f| f.kind == Kind::Fail).expect("a failure");
    window.select(fail);
    let at = playback(&window).transport.at();
    drawn(&ctx, &mut window, at);
    for size in sizes {
        let (view, frames) = cards(&ctx, &mut window, size);
        apart(&format!("failed, {size:?}"), &ctx, view, &frames, &["sim-position", "sim-cube", "sim-play", "sim-badge", "sim-checks"]);
    }
    // The least room for the cards. A part at an A index has one more row in
    // the card of the tool, more words under the playhead, and a note of the
    // view that stays. The result line is long, and a finding is selected.
    let mut a = args(&tmp("cards-turned.nc", &program(TWO_SLOTS)), TOOLS);
    a.indexed_a = Some(camcraft_gcode::IndexedA { reversed: false });
    let (ctx, mut window) = open(load(&a).expect("the inputs are good"));
    look::install(&ctx);
    // The status bar takes the height of the new letters one frame late:
    // the layout is at rest before the first click.
    drawn(&ctx, &mut window, 0);
    for _ in 0..5 {
        button(&ctx, &mut window, "Step forward");
    }
    drawn(&ctx, &mut window, 5);
    // A finding that names no line: the playhead stays where it is.
    let quiet = window.model().expect("done").findings().iter().position(|f| f.lines.is_none()).expect("a finding with no line");
    window.select(quiet);
    let result = window.model().expect("done").verdict().to_owned();
    for size in sizes {
        let (view, frames) = cards(&ctx, &mut window, size);
        apart(&format!("turned, {size:?}"), &ctx, view, &frames, &["sim-position", "sim-cube", "sim-play", "sim-badge", "sim-notes", "sim-checks"]);
        let painted = texts(&ctx, &mut window, size);
        // The last text that starts with `head`: the card of the findings comes after the result button.
        let text = |head: &str| painted.iter().rev().find(|(t, ..)| t.starts_with(head)).unwrap_or_else(|| panic!("{size:?}: {head:?} is not painted: {painted:?}"));
        // The note of the view is at the right, and the cards of the left side do not reach it.
        let (note, checks) = (card_of(&ctx, "sim-notes"), card_of(&ctx, "sim-checks"));
        assert!(note.contains_rect(text("The machine does not pose here").1) && note.left() > checks.right(), "{size:?}: {note:?} {checks:?}");
        // The card of the findings has its head in full: the result line and
        // the counts, in letters of one size.
        let (line, counts) = (text(&result), text("part.nc - "));
        assert!(checks.contains_rect(line.1) && line.1 == line.2 && counts.1 == counts.2 && line.1.bottom() <= counts.1.top(), "{size:?}: {line:?} {counts:?} in {checks:?}");
        let rows = line.1.height() / counts.1.height();
        assert!((rows - rows.round()).abs() < 0.1, "{size:?}: the result line is {rows} rows of the letters of the counts");
        // The selected message has its full height, and more than one row of the list is over it.
        let message = painted.iter().find(|(_, at, _)| checks.contains(at.center())).expect("the selected finding").1;
        assert!(checks.bottom() - message.top() >= 96.0 && window.drawn_findings().len() > 1, "{size:?}: {message:?} in {checks:?}, rows {:?}", window.drawn_findings());
    }
}

#[test]
fn a_head_that_is_higher_than_its_room_scrolls_and_the_card_keeps_its_place() {
    // Fifty failures of one check. The list has forty of them, and the head
    // of the card has one more line, of two rows, for the others.
    const MORE: &str = "FAIL  stock: 10 more findings are not listed";
    let (ctx, mut window) = open(loaded("cards-head.nc", &dives(25, 2)));
    look::install(&ctx);
    let fail = window.model().expect("done").findings().iter().position(|f| f.kind == Kind::Fail).expect("a failure");
    window.select(fail);
    let at = playback(&window).transport.at();
    drawn(&ctx, &mut window, at);
    // How often the head shows in full, and how often a part of it only.
    let (mut whole, mut scrolled) = (0, 0);
    // From the least size down, to a window that is lower than the program makes it.
    for low in 0..80_u16 {
        let size = egui::vec2(LEAST_SIZE[0], LEAST_SIZE[1] - 2.0 * f32::from(low));
        let (view, frames) = cards(&ctx, &mut window, size);
        if card_of(&ctx, "sim-checks").top() < card_of(&ctx, "sim-position").bottom() {
            // The card of the findings has its least height, and no room is left for it under the card of the tool.
            break;
        }
        apart(&format!("{size:?}"), &ctx, view, &frames, &["sim-position", "sim-cube", "sim-play", "sim-badge", "sim-checks"]);
        let painted = texts(&ctx, &mut window, size);
        match painted.iter().find(|(t, ..)| t.starts_with(MORE)) {
            Some((_, at, shown)) if at == shown => whole += 1,
            _ => {
                // The head gives way last: the selected message has its least height by then.
                // It is the first text of the card, and a part of it can be cut.
                let checks = card_of(&ctx, "sim-checks");
                let message = painted.iter().find(|(.., shown)| shown.is_positive() && checks.contains(shown.center())).expect("the selected finding").2;
                assert!(checks.bottom() - message.top() < 60.0, "{size:?}: {message:?} in {checks:?}");
                scrolled += 1;
            }
        }
    }
    assert!(whole > 0 && scrolled > 0, "the head shows in full at {whole} heights, and scrolls at {scrolled}");
}

#[test]
fn notes_that_are_higher_than_their_room_scroll_and_the_card_keeps_its_place() {
    // Two notes that stay: the path of this long program does not show each move, and the machine does not pose with the part at an A index.
    let long = TWO_SLOTS.to_owned() + &"G2 I-4. J0. F600.\n".repeat(130);
    let mut a = args(&tmp("cards-notes.nc", &program(&long)), TOOLS);
    a.indexed_a = Some(camcraft_gcode::IndexedA { reversed: false });
    let (ctx, mut window) = open(load(&a).expect("the inputs are good"));
    look::install(&ctx);
    drawn(&ctx, &mut window, 0);
    for _ in 0..5 {
        button(&ctx, &mut window, "Step forward");
    }
    drawn(&ctx, &mut window, 5);
    // How often the last note shows in full, and how often a part of it only, or none of it:
    // from the least size down, to a window that is lower than the program makes it.
    let (mut whole, mut scrolled) = (0, 0);
    for low in 0..120_u16 {
        let size = egui::vec2(LEAST_SIZE[0], LEAST_SIZE[1] - 2.0 * f32::from(low));
        let (view, _) = cards(&ctx, &mut window, size);
        let (notes, cube) = (card_of(&ctx, "sim-notes"), card_of(&ctx, "sim-cube"));
        let under = card_of(&ctx, "sim-badge").top().min(card_of(&ctx, "sim-play").top());
        // The turn ends where no room for a note is left between the view cube and the cards under it.
        if under - cube.bottom() < 60.0 {
            break;
        }
        // The card is in its room: under the view cube, and over the result button and the card of the playhead.
        assert!(view.contains_rect(notes) && notes.top() > cube.bottom() && notes.bottom() < under, "{size:?}: the notes at {notes:?}, the cube at {cube:?}, the next card at {under}");
        let painted = texts(&ctx, &mut window, size);
        // The first note is at the top of the card. The last one gives way.
        let first = painted.iter().find(|(t, ..)| t.starts_with("The path shows the moves")).unwrap_or_else(|| panic!("{size:?}: the first note is not painted")).2;
        assert!(first.is_positive() && notes.contains_rect(first) && first.top() - notes.top() < 12.0, "{size:?}: {first:?} in {notes:?}");
        let in_full = painted.iter().any(|(t, at, shown)| t.starts_with("The machine does not pose here") && at == shown);
        *(if in_full { &mut whole } else { &mut scrolled }) += 1;
    }
    assert!(whole > 0 && scrolled > 0, "the notes show in full at {whole} heights, and scroll at {scrolled}");
}

#[test]
fn the_open_findings_do_not_lie_on_the_card_of_the_playhead_at_any_width() {
    let (ctx, mut window) = open(loaded("cards-widths.nc", ""));
    look::install(&ctx);
    drawn(&ctx, &mut window, 0);
    button(&ctx, &mut window, "Show findings");
    // How often the result button is at the left of the card of the playhead, and how often over it.
    let (mut beside, mut over) = (0, 0);
    for step in 0..46_u16 {
        let size = egui::vec2(1000.0 + 20.0 * f32::from(step), 800.0);
        let (view, frames) = cards(&ctx, &mut window, size);
        apart(&format!("{size:?}"), &ctx, view, &frames, &["sim-position", "sim-cube", "sim-play", "sim-badge", "sim-checks"]);
        let (result, play) = (card_of(&ctx, "sim-badge"), card_of(&ctx, "sim-play"));
        if (result.bottom() - play.bottom()).abs() < 1.0 {
            beside += 1;
        } else {
            assert!(result.bottom() < play.top(), "{size:?}: {result:?} {play:?}");
            over += 1;
        }
    }
    assert!(beside > 0 && over > 0, "the widths have the button at each of its two places: {beside} beside, {over} over");
}

#[test]
fn the_window_paints_the_room_that_a_drag_of_the_edge_of_the_listing_opens() {
    let (ctx, mut window) = open(loaded("cards-ground.nc", ""));
    frame(&ctx, &mut window, Vec::new());
    let edge = view(&ctx).right();
    let (at, to) = (Pos2::new(edge, 300.0), Pos2::new(edge + 60.0, 300.0));
    let press = |pos, pressed| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
    frame(&ctx, &mut window, vec![Event::PointerMoved(at)]);
    frame(&ctx, &mut window, vec![press(at, true)]);
    // In this frame the listing is narrower, and the view has its place of
    // the frame before: the strip between the two belongs to neither.
    let painted = rects(&ctx, &mut window, SIZE, vec![Event::PointerMoved(to)]);
    let probe = Pos2::new(edge + 30.0, 300.0);
    let ground = ctx.global_style().visuals.panel_fill;
    let over: Vec<_> = painted.iter().filter(|(rect, ..)| rect.contains(probe)).collect();
    assert!(over.iter().any(|(_, fill, _)| *fill == ground), "nothing with the fill of a panel is at {probe:?}: {over:?}");
    frame(&ctx, &mut window, vec![press(to, false)]);
    for _ in 0..3 {
        frame(&ctx, &mut window, Vec::new());
    }
    // The listing did follow the pointer: the view is wider by the drag.
    let now = view(&ctx).right();
    assert!((now - (edge + 60.0)).abs() < 2.0, "the edge went from {edge} to {now}");
}

#[test]
fn a_drag_and_a_scroll_on_a_card_do_not_move_the_eye() {
    let (ctx, mut window) = open(loaded("layout-on-card.nc", ""));
    frame(&ctx, &mut window, Vec::new());
    let eye = window.camera().expect("a camera");
    // On the card of the tool, in its margin: on no text and on no button.
    let on_card = starts(&ctx, &mut window, "X ").left_top() - egui::vec2(5.0, 4.0);
    let free = view(&ctx).center();
    let wheel = |pos| {
        let turn = Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(0.0, 120.0),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Unknown,
            modifiers: egui::Modifiers::NONE,
        };
        vec![vec![Event::PointerMoved(pos)], vec![turn]]
    };
    let drag = |pos: Pos2| {
        let press = |pos, pressed| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
        let to = pos + egui::vec2(80.0, 30.0);
        vec![vec![Event::PointerMoved(pos)], vec![press(pos, true)], vec![Event::PointerMoved(to)], vec![press(to, false)]]
    };
    let mut after = |steps: Vec<Vec<Event>>| {
        for events in steps {
            frame(&ctx, &mut window, events);
        }
        // The scroll comes over some frames.
        for _ in 0..20 {
            frame(&ctx, &mut window, Vec::new());
        }
        window.camera().expect("a camera")
    };
    assert_eq!(after(drag(on_card)), eye, "a drag on the card");
    assert_eq!(after(wheel(on_card)), eye, "a scroll on the card");
    // The same on the free view moves it: the card stopped them, not the test.
    let scrolled = after(wheel(free));
    assert_ne!(scrolled, eye, "a scroll on the view");
    assert_ne!(after(drag(free)), scrolled, "a drag on the view");
}
