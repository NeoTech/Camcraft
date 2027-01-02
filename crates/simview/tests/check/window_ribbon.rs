//! #9456: the top bar and the ribbon of the window, in a plain egui context:
//! their places, the switches of the ribbon and what each one shows, the
//! icons, the keys, and the window of a check that runs or that did not
//! run. Run with `cargo test -p camcraft-simview --features window`.
//!
//! Gate map: covers camcraft-simview src/window.rs, src/window/top.rs and src/window/ribbon.rs.
//!
//! Provenance: our own tests over our own fixtures; the contrast of a line
//! of a control as W3C WCAG 2.1 defines it (success criterion 1.4.11).

use std::sync::mpsc;
use std::time::Duration;

use camcraft_simview::viewer::Job;
use camcraft_simview::window::{MACHINE_HEAD, Window, look};
use egui::epaint::ColorMode;
use egui::{Color32, Event, Id, Key, PointerButton, Rect, Shape, Theme};

use super::playback::loaded;
use super::window_contrast::{over, ratio, read};
use super::window_layout::view;
use super::window_path::{lines, shapes, shapes_in, shapes_with};
use super::window_playback::{button, drawn, frame, frame_in, key, open, open_as, place, words};

/// The buttons of the ribbon, from the left.
const NAMES: [&str; 4] = ["Toolpath", "Machine", "Findings", "Fit view"];
/// The lower edge of the top bar, and of the ribbon under it.
const BAR: f32 = 36.0;
const RIBBON: f32 = 36.0 + 72.0;

fn at(ctx: &egui::Context, name: &'static str) -> Rect {
    ctx.read_response(Id::unique(("sim-ribbon", name))).unwrap_or_else(|| panic!("no button {name:?} in the ribbon")).rect
}

/// Whether `shapes` paint the switch `name` as on: on the ground of a selection.
fn on_in(ctx: &egui::Context, shapes: &[Shape], name: &'static str) -> bool {
    let (rect, fill) = (at(ctx, name), ctx.global_style().visuals.selection.bg_fill);
    shapes.iter().any(|shape| matches!(shape, Shape::Rect(r) if r.rect == rect && r.fill == fill))
}

fn on(ctx: &egui::Context, window: &mut Window, name: &'static str) -> bool {
    let all = shapes(ctx, window);
    on_in(ctx, &all, name)
}

/// The frame of a switch that is on, on the button at `rect`: the line at the edge of its ground.
fn on_frame(shapes: &[Shape], rect: Rect) -> Option<egui::Stroke> {
    shapes.iter().find_map(|shape| match shape {
        Shape::Rect(r) if r.rect == rect && r.stroke.width > 0.0 => Some(r.stroke),
        _ => None,
    })
}

/// The frame of the focus on the button at `rect`, and its colour: a line of 2 points in the button, about its middle.
fn focus_frame(shapes: &[Shape], rect: Rect) -> Option<(Rect, Color32)> {
    shapes.iter().find_map(|shape| match shape {
        Shape::Rect(r) if r.stroke.width == 2.0 && rect.contains_rect(r.rect) && (r.rect.center() - rect.center()).length() < 0.01 => Some((r.rect, r.stroke.color)),
        _ => None,
    })
}

/// The lines of the path that one frame paints.
fn path(ctx: &egui::Context, window: &mut Window) -> usize {
    lines(&shapes(ctx, window)).len()
}

/// The edges of the spindle side of the machine that one frame paints.
fn machine(ctx: &egui::Context, window: &mut Window) -> usize {
    shapes(ctx, window).iter().filter(|shape| matches!(shape, Shape::LineSegment { stroke, .. } if stroke.color == MACHINE_HEAD)).count()
}

/// Each text among `shapes`, one on a line.
pub(super) fn texts(shapes: &[Shape]) -> String {
    shapes.iter().filter_map(|shape| if let Shape::Text(t) = shape { Some(t.galley.text().to_owned() + "\n") } else { None }).collect()
}

/// The ink of each line of the icon of the button in `rect`.
fn icon_inks(shapes: &[Shape], rect: Rect) -> Vec<Color32> {
    let ink = |shape: &Shape| match shape {
        Shape::Path(p) if !p.closed && p.points.iter().all(|at| rect.contains(*at)) => match p.stroke.color {
            ColorMode::Solid(colour) => Some(colour),
            ColorMode::UV(_) => None,
        },
        _ => None,
    };
    shapes.iter().filter_map(ink).collect()
}

#[test]
fn the_top_bar_and_the_ribbon_are_over_the_view_and_the_listing() {
    let (ctx, mut window) = open(loaded("ribbon-places.nc", ""));
    let painted = frame(&ctx, &mut window, Vec::new());
    // The top bar: the name of the program at the left, then the file.
    let (name, file) = (place(&ctx, &mut window, "CamCraft Simulator"), place(&ctx, &mut window, "part.nc"));
    assert!(name.left() < 20.0 && name.top() >= 0.0 && name.bottom() <= BAR, "{name:?}");
    assert!(file.left() > name.right() && file.top() >= 0.0 && file.bottom() <= BAR, "{file:?}");
    // The window names the file there, and at no other place: the head of the listing does not.
    assert_eq!(painted.iter().filter(|(text, _)| text == "part.nc").count(), 1, "{painted:?}");
    // The ribbon is under it: its buttons from the left, each with its name in its lower half.
    let buttons = NAMES.map(|name| at(&ctx, name));
    let all = shapes(&ctx, &mut window);
    let mut icons = Vec::new();
    for (name, rect) in NAMES.into_iter().zip(buttons) {
        assert!(rect.top() >= BAR && rect.bottom() <= RIBBON && (rect.width() - 68.0).abs() < 0.01 && (rect.height() - 48.0).abs() < 0.01, "{name}: {rect:?}");
        let text = place(&ctx, &mut window, name);
        assert!(rect.contains_rect(text) && text.top() > rect.center().y && (text.center().x - rect.center().x).abs() < 1.0, "{name}: {text:?} in {rect:?}");
        // The lines of its icon are in the button, over the name.
        let line = |shape: &&Shape| matches!(shape, Shape::Path(p) if !p.closed && p.points.iter().all(|at| rect.contains(*at) && at.y <= text.top()));
        icons.push(all.iter().filter(line).count());
    }
    // Each button has its own icon: the path of one line, the machine of two, the list of six, the frame of five.
    assert_eq!(icons, [1, 2, 6, 5]);
    for pair in buttons.windows(2) {
        assert!(pair[0].right() <= pair[1].left() && pair[0].top() == pair[1].top(), "{buttons:?}");
    }
    // One rule is between the two groups, from the top of the ribbon to its lower edge.
    let rule = |shape: &&Shape| matches!(shape, Shape::LineSegment { points, .. } if points[0].x == points[1].x && points[0].x > buttons[2].right() && points[0].x < buttons[3].left() && points[0].y.min(points[1].y) >= BAR && points[0].y.max(points[1].y) <= RIBBON);
    assert_eq!(all.iter().filter(rule).count(), 1, "the rule between {:?} and {:?}", buttons[2], buttons[3]);
    // The name of each group is under its buttons, in their middle.
    let (show, eye) = (place(&ctx, &mut window, "Show"), place(&ctx, &mut window, "View"));
    let middle = 0.5 * (buttons[0].left() + buttons[2].right());
    assert!(show.top() >= buttons[0].bottom() && show.bottom() <= RIBBON && (show.center().x - middle).abs() < 1.0, "{show:?} {buttons:?}");
    assert!(eye.top() >= buttons[3].bottom() && eye.bottom() <= RIBBON && (eye.center().x - buttons[3].center().x).abs() < 1.0, "{eye:?} {buttons:?}");
    // The view and the listing start under the ribbon.
    let (rect, head) = (view(&ctx), place(&ctx, &mut window, "G-code"));
    assert!(rect.top() == RIBBON && head.top() >= RIBBON && head.left() >= rect.right(), "{rect:?} {head:?}");
}

#[test]
fn the_switches_of_the_ribbon_show_and_hide_the_path_the_machine_and_the_findings() {
    let (ctx, mut window) = open(loaded("ribbon-switches.nc", ""));
    drawn(&ctx, &mut window, 0);
    // At the start the path and the machine are shown. The check is not judged: its findings are closed.
    assert!(path(&ctx, &mut window) > 0 && machine(&ctx, &mut window) > 0);
    assert_eq!(NAMES.map(|name| on(&ctx, &mut window, name)), [true, true, false, false]);
    button(&ctx, &mut window, "Toolpath");
    assert_eq!((path(&ctx, &mut window), on(&ctx, &mut window, "Toolpath")), (0, false));
    assert!(machine(&ctx, &mut window) > 0 && on(&ctx, &mut window, "Machine"), "the machine stays");
    button(&ctx, &mut window, "Machine");
    assert_eq!((machine(&ctx, &mut window), on(&ctx, &mut window, "Machine")), (0, false));
    button(&ctx, &mut window, "Toolpath");
    assert!(path(&ctx, &mut window) > 0 && on(&ctx, &mut window, "Toolpath") && machine(&ctx, &mut window) == 0);
    button(&ctx, &mut window, "Machine");
    assert!(machine(&ctx, &mut window) > 0 && on(&ctx, &mut window, "Machine"));
    // The switch of the findings and the result button of the view are one state.
    button(&ctx, &mut window, "Findings");
    let painted = words(&ctx, &mut window);
    assert!(painted.contains("Hide findings\n") && painted.contains("Select a finding") && on(&ctx, &mut window, "Findings"), "{painted}");
    button(&ctx, &mut window, "Hide findings");
    assert!(words(&ctx, &mut window).contains("Show findings\n") && !on(&ctx, &mut window, "Findings"));
    button(&ctx, &mut window, "Show findings");
    assert!(words(&ctx, &mut window).contains("Hide findings\n") && on(&ctx, &mut window, "Findings"));
    button(&ctx, &mut window, "Findings");
    assert!(words(&ctx, &mut window).contains("Show findings\n") && !on(&ctx, &mut window, "Findings"));
    // "Fit view" does one thing: it is not a switch, and it is never on.
    button(&ctx, &mut window, "Fit view");
    assert_eq!(NAMES.map(|name| on(&ctx, &mut window, name)), [true, true, false, false]);
}

#[test]
fn a_switch_and_what_it_shows_change_in_the_frame_of_the_click() {
    // The frame of the click has the new state of each: the user waits for no later frame.
    let (ctx, mut window) = open(loaded("ribbon-frame.nc", ""));
    drawn(&ctx, &mut window, 0);
    let click = |window: &mut Window, name: &'static str| {
        let pos = at(&ctx, name).center();
        let to = |pressed| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
        frame(&ctx, window, vec![Event::PointerMoved(pos)]);
        frame(&ctx, window, vec![to(true)]);
        shapes_with(&ctx, window, vec![to(false)])
    };
    let all = click(&mut window, "Toolpath");
    assert!(lines(&all).is_empty() && !on_in(&ctx, &all, "Toolpath"), "the path is off in the frame of the click");
    let all = click(&mut window, "Toolpath");
    assert!(!lines(&all).is_empty() && on_in(&ctx, &all, "Toolpath"), "the path is on in the frame of the click");
    let all = click(&mut window, "Findings");
    let painted = texts(&all);
    assert!(on_in(&ctx, &all, "Findings") && painted.contains("Hide findings\n") && painted.contains("Select a finding"), "{painted}");
    let all = click(&mut window, "Findings");
    let painted = texts(&all);
    assert!(!on_in(&ctx, &all, "Findings") && painted.contains("Show findings\n") && !painted.contains("Select a finding"), "{painted}");
}

#[test]
fn the_switch_of_the_findings_is_on_in_the_first_frame_that_shows_a_failed_check() {
    let model = loaded("ribbon-first.nc", "G0 Z10.\nG0 X350.\n");
    let mut window = Window::new("part.nc".to_owned(), Job::spawn(move || Ok(model)));
    let ctx = egui::Context::default();
    // The first frame that shows the result has the switch on: the user waits for no later frame.
    let first = (0..2000).find_map(|_| {
        let all = shapes(&ctx, &mut window);
        let done = texts(&all).contains("result: FAILED\n");
        if !done {
            std::thread::sleep(Duration::from_millis(5));
        }
        done.then_some(all)
    });
    let first = first.expect("the check ends");
    assert!(on_in(&ctx, &first, "Findings") && texts(&first).contains("Hide findings\n"), "{}", texts(&first));
    assert!(on_in(&ctx, &first, "Toolpath") && on_in(&ctx, &first, "Machine") && !on_in(&ctx, &first, "Fit view"));
}

#[test]
fn a_click_on_the_switch_of_the_findings_holds_in_a_view_with_no_room_for_a_card() {
    let (ctx, mut window) = open(loaded("ribbon-small.nc", ""));
    // A view of this height has the picture alone: no card of the findings is drawn.
    let small = egui::vec2(1100.0, 288.0);
    let on = |window: &mut Window| {
        let all = shapes_in(&ctx, window, small, Vec::new());
        assert!(!texts(&all).contains("findings\n"), "the view has no card: {}", texts(&all));
        on_in(&ctx, &all, "Findings")
    };
    for _ in 0..4 {
        frame_in(&ctx, &mut window, small, Vec::new());
    }
    assert!(!on(&mut window), "the check is not judged: its findings are closed");
    // A finding that is selected from outside opens the findings. Here it waits for a card.
    window.select(0);
    assert!(on(&mut window) && on(&mut window), "the switch is on");
    // A click on the switch has the last word: the switch is off, and it stays off.
    let pos = at(&ctx, "Findings").center();
    let to = |pressed| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
    for events in [vec![Event::PointerMoved(pos)], vec![to(true)], vec![to(false)], vec![Event::PointerGone]] {
        frame_in(&ctx, &mut window, small, events);
    }
    assert!(!on(&mut window) && !on(&mut window), "the switch stays off");
    // With room again the card is closed, as the click left it.
    let painted = words(&ctx, &mut window);
    assert!(painted.contains("Show findings\n") && !painted.contains("Select a finding"), "{painted}");
}

#[test]
fn each_button_is_in_its_inks_of_the_look_and_its_icon_reads_in_both_themes() {
    for theme in [Theme::Light, Theme::Dark] {
        let t = if theme == Theme::Dark { solidcraft_theme::Tokens::dark() } else { solidcraft_theme::Tokens::light() };
        let (ctx, mut window) = open(loaded("ribbon-icons.nc", ""));
        look::install(&ctx);
        ctx.set_theme(theme);
        frame(&ctx, &mut window, Vec::new());
        let all = shapes(&ctx, &mut window);
        assert_eq!(ctx.global_style().visuals.dark_mode, theme == Theme::Dark);
        assert_eq!(NAMES.map(|name| on_in(&ctx, &all, name)), [true, true, false, false], "{theme:?}");
        for name in NAMES {
            let rect = at(&ctx, name);
            // A switch that is on has the ground and the ink of a selection, for
            // its name and for its icon. Each other button is on the panel.
            let (ground, word, line) = if on_in(&ctx, &all, name) { (t.accent_soft, t.selected_ink, t.selected_ink) } else { (t.panel, t.text, t.icon) };
            let lines = icon_inks(&all, rect);
            assert!(!lines.is_empty() && lines.iter().all(|ink| *ink == line), "{theme:?} {name}: the icon is in {lines:?}, not in {line:?}");
            let named = |shape: &Shape| match shape {
                Shape::Text(text) if text.galley.text() == name => text.galley.job.sections.first().map(|section| section.format.color),
                _ => None,
            };
            assert_eq!(all.iter().find_map(named), Some(word), "{theme:?} {name}: the ink of the name");
            // WCAG 2.1, success criterion 1.4.11: 3:1 for the lines of a control.
            assert!(ratio(over(line, ground), ground) >= 3.0, "{theme:?} {name}: {:.2}:1", ratio(over(line, ground), ground));
            // The ground of a selection does not read on the panel by itself. A switch that is on has a frame in
            // the ink of the selection, which reads on the panel and on its own ground. No other button has a frame.
            match on_frame(&all, rect) {
                Some(mark) if on_in(&ctx, &all, name) => {
                    assert!(mark.width >= 1.0 && mark.color == t.selected_ink, "{theme:?} {name}: {mark:?}");
                    for under in [t.panel, t.accent_soft] {
                        assert!(ratio(over(mark.color, under), under) >= 3.0, "{theme:?} {name}: the frame reads {:.2}:1 on {under:?}", ratio(over(mark.color, under), under));
                    }
                }
                mark => assert!(mark.is_none() && !on_in(&ctx, &all, name), "{theme:?} {name}: the frame of a switch that is on is {mark:?}"),
            }
        }
        // Under the pointer a button that is not on has the ground of a hover. Its name and its icon read on it.
        let rect = at(&ctx, "Fit view");
        frame(&ctx, &mut window, vec![Event::PointerMoved(rect.center())]);
        let hot = shapes(&ctx, &mut window);
        let name = read(&hot, t.panel).into_iter().find(|p| p.text == "Fit view").expect("the name of the button");
        assert_eq!(name.ground, t.hover, "{theme:?}: the ground of a button under the pointer");
        assert!(ratio(name.ink, name.ground) >= 4.5, "{theme:?}: the name reads {:.2}:1 under the pointer", ratio(name.ink, name.ground));
        let lines = icon_inks(&hot, rect);
        assert!(!lines.is_empty() && lines.iter().all(|ink| ratio(over(*ink, t.hover), t.hover) >= 3.0), "{theme:?}: the icon under the pointer is in {lines:?}");
        // The frame of the focus reads on a switch that is on and on a button on the panel. It is inside
        // the frame of a switch that is on, with a gap: the switch with the focus shows that it is on.
        frame(&ctx, &mut window, vec![Event::PointerGone]);
        for (name, ground, tabs) in [("Toolpath", t.accent_soft, 1), ("Fit view", t.panel, 3)] {
            for _ in 0..tabs {
                frame(&ctx, &mut window, key(Key::Tab));
            }
            let (all, rect) = (shapes(&ctx, &mut window), at(&ctx, name));
            let (place, framed) = focus_frame(&all, rect).unwrap_or_else(|| panic!("{theme:?} {name}: no frame of the focus"));
            assert!(ratio(over(framed, ground), ground) >= 3.0, "{theme:?} {name}: the frame reads {:.2}:1", ratio(over(framed, ground), ground));
            let mark = on_frame(&all, rect);
            assert!(rect.shrink(2.0).contains_rect(place) && mark.is_some() == (name == "Toolpath"), "{theme:?} {name}: the focus at {place:?} in {rect:?}, and the frame {mark:?}");
        }
    }
}

#[test]
fn the_keys_work_the_ribbon() {
    let (ctx, mut window) = open(loaded("ribbon-keys.nc", ""));
    drawn(&ctx, &mut window, 0);
    let focused = |ctx: &egui::Context| ctx.memory(|m| m.focused());
    // A frame of 2 points on the button that has the focus.
    let framed = |ctx: &egui::Context, window: &mut Window, name: &'static str| {
        let all = shapes(ctx, window);
        focus_frame(&all, at(ctx, name)).is_some()
    };
    // The first Tab gives the focus to the first button of the ribbon.
    frame(&ctx, &mut window, key(Key::Tab));
    frame(&ctx, &mut window, Vec::new());
    assert_eq!(focused(&ctx), Some(Id::unique(("sim-ribbon", "Toolpath"))));
    assert!(framed(&ctx, &mut window, "Toolpath") && !framed(&ctx, &mut window, "Machine"));
    // The space bar and the Enter key work it, and it keeps the focus.
    frame(&ctx, &mut window, key(Key::Space));
    frame(&ctx, &mut window, Vec::new());
    assert!(path(&ctx, &mut window) == 0 && !on(&ctx, &mut window, "Toolpath"));
    frame(&ctx, &mut window, key(Key::Enter));
    frame(&ctx, &mut window, Vec::new());
    assert!(path(&ctx, &mut window) > 0 && on(&ctx, &mut window, "Toolpath"));
    assert_eq!(focused(&ctx), Some(Id::unique(("sim-ribbon", "Toolpath"))));
    // The next Tab is the next button. The machine goes, and its switch stays, with the focus.
    frame(&ctx, &mut window, key(Key::Tab));
    frame(&ctx, &mut window, Vec::new());
    assert_eq!(focused(&ctx), Some(Id::unique(("sim-ribbon", "Machine"))));
    frame(&ctx, &mut window, key(Key::Space));
    frame(&ctx, &mut window, Vec::new());
    assert!(machine(&ctx, &mut window) == 0 && !on(&ctx, &mut window, "Machine") && framed(&ctx, &mut window, "Machine"));
    assert_eq!(focused(&ctx), Some(Id::unique(("sim-ribbon", "Machine"))));
}

#[test]
fn a_check_that_runs_or_that_did_not_run_has_the_top_bar_and_no_ribbon() {
    let (go, wait) = mpsc::channel::<()>();
    let job = Job::spawn(move || {
        let _ = wait.recv();
        Err("jobs/part.nc: no such file".to_owned())
    });
    let mut window = Window::new("jobs/part.nc".to_owned(), job);
    let ctx = egui::Context::default();
    frame(&ctx, &mut window, Vec::new());
    // While the check runs: the bar with the name of the file, and no result.
    let painted = words(&ctx, &mut window);
    for (text, shown) in [("CamCraft Simulator\n", true), ("Checking jobs/part.nc - no verdict yet\n", true), ("Toolpath\n", false), ("Fit view\n", false), ("result:", false)] {
        assert_eq!(painted.contains(text), shown, "{text:?}:\n{painted}");
    }
    let (file, said) = (place(&ctx, &mut window, "part.nc"), place(&ctx, &mut window, "Checking jobs/part.nc - no verdict yet"));
    assert!(file.bottom() <= BAR && said.top() >= BAR, "{file:?} {said:?}");
    go.send(()).expect("the worker waits");
    while window.exit_code() == 3 {
        frame(&ctx, &mut window, Vec::new());
    }
    // A check that did not run: the bar, the error, and no ribbon.
    let painted = words(&ctx, &mut window);
    for (text, shown) in [("CamCraft Simulator\n", true), ("ERROR - the program was not checked\n", true), ("Toolpath\n", false), ("Fit view\n", false), ("result:", false)] {
        assert_eq!(painted.contains(text), shown, "{text:?}:\n{painted}");
    }
    let (file, said) = (place(&ctx, &mut window, "part.nc"), place(&ctx, &mut window, "ERROR - the program was not checked"));
    assert!(file.bottom() <= BAR && said.top() >= BAR, "{file:?} {said:?}");
    // A program with no 3D playback has no view to change: the bar, and no ribbon. Its findings start under the bar.
    let (ctx, mut window) = open(loaded("ribbon-refused.nc", "G55\nG0 X0. Y0. Z10.\n"));
    let painted = words(&ctx, &mut window);
    for (text, shown) in [("CamCraft Simulator\n", true), ("No 3D playback of this program\n", true), ("result:", true), ("Toolpath\n", false), ("Fit view\n", false)] {
        assert_eq!(painted.contains(text), shown, "{text:?}:\n{painted}");
    }
    let head = place(&ctx, &mut window, "No 3D playback of this program");
    assert!(head.top() >= BAR && head.top() < BAR + 30.0, "{head:?}");
}

#[test]
fn a_long_file_name_in_the_top_bar_is_cut_and_the_pointer_shows_the_path() {
    // A name of 303 characters, in a directory.
    let name = "long-name-".repeat(30) + ".nc";
    let path = format!("jobs/{name}");
    let (ctx, mut window) = open_as(&path, loaded("ribbon-long.nc", ""));
    let painted = frame(&ctx, &mut window, Vec::new());
    let (_, cut) = painted.iter().find(|(text, rect)| *text == name && rect.bottom() <= BAR).unwrap_or_else(|| panic!("the name is not in the bar: {painted:?}"));
    // On one row, and inside the bar with its margin.
    assert!(cut.right() <= 1100.0 - 11.5 && cut.height() < 20.0 && cut.width() > 600.0, "{cut:?}");
    // The pointer on the name shows the path, after the time of egui's own clock.
    frame(&ctx, &mut window, vec![Event::PointerMoved(cut.center())]);
    let shown = (0..90).map(|_| frame(&ctx, &mut window, Vec::new())).last().unwrap_or_default();
    assert!(shown.iter().any(|(text, _)| *text == path), "{shown:?}");
}
