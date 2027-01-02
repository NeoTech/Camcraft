//! #9456: the layout of the window, in a plain egui context: the top bar and
//! the ribbon, the 3D view in the middle with its cards over it, the listing
//! at its right, and the status bar below. Run with
//! `cargo test -p camcraft-simview --features window`.
//!
//! Gate map: covers camcraft-simview src/window.rs and src/window.
//!
//! Provenance: our own tests over our own fixtures.

use std::time::Duration;

use camcraft_simview::check::report::Kind;
use camcraft_simview::viewer::{load, Job};
use camcraft_simview::window::Window;
use egui::{Event, Id, Key, PointerButton, Rect};

use super::playback::loaded;
use super::viewer::args;
use super::window_cards::dives;
use super::window_playback::{button, frame, frame_in, key, open, place, playback, thick, words};
use super::window_tools::{row, row_id};
use super::{program, tmp, tree_mch, TOOLS};

/// The place of the 3D view. Between two frames egui gives the place of the
/// frame before the last one, so a test reads it when the layout is at rest.
pub(super) fn view(ctx: &egui::Context) -> Rect {
    ctx.read_response(Id::unique("sim-picture")).expect("the view").rect
}

/// The place of the first painted text that starts with `head`.
pub(super) fn starts(ctx: &egui::Context, window: &mut Window, head: &str) -> Rect {
    let painted = frame(ctx, window, Vec::new());
    painted.iter().find(|(t, _)| t.starts_with(head)).unwrap_or_else(|| panic!("no text starts with {head:?}: {painted:?}")).1
}

/// Each painted text, its runs of spaces made one space.
fn squeezed(ctx: &egui::Context, window: &mut Window) -> String {
    frame(ctx, window, Vec::new()).into_iter().map(|(t, _)| t.split_whitespace().collect::<Vec<_>>().join(" ") + "\n").collect()
}

#[test]
fn the_view_is_the_large_middle_with_the_listing_at_its_right_and_the_status_bar_below() {
    let (ctx, mut window) = open(loaded("layout-view.nc", ""));
    frame(&ctx, &mut window, Vec::new());
    let view = view(&ctx);
    // From the left edge of the window and from the lower edge of the ribbon, and most of the window each way.
    assert!(view.left() == 0.0 && view.top() == 36.0 + 72.0, "{view:?}");
    assert!(view.width() > 0.6 * 1100.0 && view.height() > 0.8 * 750.0, "{view:?}");
    let line = ctx.read_response(Id::unique(("sim-line", 1_usize))).expect("the listing").rect;
    let head = place(&ctx, &mut window, "G-code");
    assert!(line.left() >= view.right() && head.left() >= view.right() && head.bottom() <= line.top(), "{view:?} {head:?} {line:?}");
    // The head of the listing has the line of the playhead, under the ribbon. The top bar has the file.
    let at = place(&ctx, &mut window, "line 8 of 15");
    assert!(at.left() >= view.right() && at.top() >= view.top() && at.bottom() <= line.top(), "{at:?}");
    let file = place(&ctx, &mut window, "part.nc");
    assert!(file.bottom() <= 36.0 && file.right() < view.right(), "{file:?}");
    // The status bar is under the two, as wide as the window.
    let said = starts(&ctx, &mut window, "Material only, not a check.");
    let unit = place(&ctx, &mut window, "mm");
    assert!(said.top() >= view.bottom() && said.left() < 20.0, "{said:?}");
    assert!(unit.top() >= view.bottom() && unit.left() > view.right(), "{unit:?}");
    assert!(window.drawn_lines().len() == 15, "each line of the program is drawn: {:?}", window.drawn_lines());
}

#[test]
fn the_listing_is_as_high_as_the_window() {
    // A program with more lines than the listing shows. egui lays out one
    // row more than it shows: the row before that one ends at the tool list,
    // which ends at the status bar.
    let (ctx, mut window) = open(loaded("layout-high.nc", &"(x)\n".repeat(200)));
    frame(&ctx, &mut window, Vec::new());
    let (bar, lines) = (view(&ctx).bottom(), window.drawn_lines());
    // The list starts 6 points over its head.
    let list = place(&ctx, &mut window, "Tools").top() - 6.0;
    assert!((row(&ctx, 1).bottom() - bar).abs() < 2.5, "the list ends at the bar: {:?}, {bar}", row(&ctx, 1));
    let last = ctx.read_response(Id::unique(("sim-line", lines.end - 1))).expect("the last row").rect;
    assert!(lines.len() < 215 && last.top() < list && last.bottom() > list - last.height(), "{lines:?} {last:?}, the list is at {list}");
}

#[test]
fn the_status_bar_names_the_unit_the_work_offset_the_control_and_the_machine() {
    let (ctx, mut window) = open(loaded("layout-names.nc", ""));
    let places: Vec<Rect> = ["mm", "G54", "fanuc.cps", "vmc-tree.mch"].into_iter().map(|name| place(&ctx, &mut window, name)).collect();
    let bar = view(&ctx).bottom();
    for pair in places.windows(2) {
        assert!(pair[0].right() < pair[1].left(), "from the left, in this order: {places:?}");
    }
    assert!(places.iter().all(|p| p.top() >= bar && p.bottom() <= 750.0) && places[3].right() <= 1100.0, "{places:?}");
    // A program with no playback has no unit and no work offset in the bar:
    // the control and the machine only.
    const HINT: &str = "Select a finding or a marked line.";
    let (ctx, mut window) = open(loaded("layout-refused.nc", "G55\nG0 X0. Y0. Z10.\n"));
    let painted = words(&ctx, &mut window);
    for (name, shown) in [("fanuc.cps\n", true), ("vmc-tree.mch\n", true), ("mm\n", false), ("G54\n", false)] {
        assert_eq!(painted.contains(name), shown, "{name:?}:\n{painted}");
    }
    let over_a_bar = place(&ctx, &mut window, HINT);
    // A model that states no name has no bar, so its window is not smaller for one.
    let report = camcraft_simview::check::report::Report::default();
    let (ctx, mut window) = open(camcraft_simview::viewer::Model::new("G0 X1\n", &report));
    assert!(!words(&ctx, &mut window).contains("mm\n"));
    let over_none = place(&ctx, &mut window, HINT);
    assert!(over_none.top() > over_a_bar.top() + 15.0, "{over_none:?} {over_a_bar:?}");
}

#[test]
fn the_cards_stand_over_the_view_and_inside_it() {
    let (ctx, mut window) = open(loaded("layout-cards.nc", ""));
    frame(&ctx, &mut window, Vec::new());
    let view = view(&ctx);
    let (mid, low) = (view.center().x, view.center().y);
    // The tool at the upper left, the view cube at the upper right, the playhead in the middle of the lower edge.
    let tool = starts(&ctx, &mut window, "X ");
    let cube = ctx.read_response(Id::unique("sim-cube")).expect("the view cube").rect;
    let (play, speed) = (place(&ctx, &mut window, "Play"), place(&ctx, &mut window, "x64"));
    let here = place(&ctx, &mut window, "Move 1 of 5, line 8");
    let result = place(&ctx, &mut window, "result: NOT JUDGED");
    for (name, at) in [("tool", tool), ("cube", cube), ("play", play), ("speed", speed), ("here", here), ("result", result)] {
        assert!(view.shrink(8.0).contains_rect(at), "{name} {at:?} is not inside {view:?}");
    }
    assert!(tool.right() < mid && tool.bottom() < low, "{tool:?}");
    assert!(cube.left() > mid && cube.bottom() < low && (view.right() - cube.right() - 8.0).abs() < 0.5, "{cube:?}");
    assert!(play.left() < mid && speed.right() > mid && play.top() > low && here.top() > play.bottom(), "{play:?} {speed:?} {here:?}");
    assert!(((play.left() - view.left()) - (view.right() - speed.right())).abs() < 30.0, "in the middle: {play:?} {speed:?}");
    // The result is at the left, and no card lies on another.
    assert!(result.left() < play.left() && result.top() > low && (result.bottom() < play.top() || result.right() < play.left()), "{result:?} {play:?}");
    assert!(tool.bottom() < result.top(), "{tool:?} {result:?}");
}

#[test]
fn the_card_of_the_tool_follows_the_playhead_in_the_work_offset_of_the_move() {
    let (ctx, mut window) = open(loaded("layout-readout.nc", ""));
    // Before the slot of line 11: at X-30 Z-2, with the feed of that line.
    for _ in 0..3 {
        button(&ctx, &mut window, "Step forward");
    }
    let painted = squeezed(&ctx, &mut window);
    for want in ["X -30.000\n", "Y 0.000\n", "Z -2.000\n", "Tool T1, 10 mm\n", "Feed 600 mm/min\n", "Move 4 of 5, line 11\n", "line 11 of 15\n", "G54\n"] {
        assert!(painted.contains(want), "{want:?}:\n{painted}");
    }
    // Before the lift of line 12: the slot is cut, and the move is a rapid.
    button(&ctx, &mut window, "Step forward");
    let painted = squeezed(&ctx, &mut window);
    for want in ["X 30.000\n", "Z -2.000\n", "Feed rapid\n"] {
        assert!(painted.contains(want), "{want:?}:\n{painted}");
    }
    let readout = playback(&window).readout().expect("a readout");
    assert_eq!((readout.tip, readout.tool, readout.offset.as_str()), ([30.0, 0.0, -2.0], 1, "G54"));
}

#[test]
fn the_card_of_the_tool_shows_a_program_in_inches_in_mm() {
    // The slot in inches: from X-1 to X1 at Z-0.05, with a feed of 7 inches a minute.
    const INCH: &str = "%\nO0100 (TEST)\nG20\nG90 G17 G94 G54 G40 G49 G80\nT1 M6\nG43 H1\nS8000 M3\n\
G0 X-1. Y0. Z0.5\nG0 Z0.1\nG1 Z-0.05 F7.\nG1 X1. F7.\nG0 Z0.5\nM5\nM30\n%\n";
    let (ctx, mut window) = open(load(&args(&tmp("layout-inch.nc", INCH), TOOLS)).expect("the inputs are good"));
    for _ in 0..3 {
        button(&ctx, &mut window, "Step forward");
    }
    // 7 inches are 177.79999999999998 mm in the numbers of the program.
    let painted = squeezed(&ctx, &mut window);
    for want in ["X -25.400\n", "Z -1.270\n", "Feed 177.8 mm/min\n", "Move 4 of 5, line 11\n", "mm\n"] {
        assert!(painted.contains(want), "{want:?}:\n{painted}");
    }
}

#[test]
fn the_result_button_opens_and_closes_the_findings() {
    // A check that is not judged leaves the view free: the button has its result.
    let (ctx, mut window) = open(loaded("layout-result.nc", ""));
    let first = Id::unique(("sim-finding", 0_usize));
    let painted = words(&ctx, &mut window);
    assert!(painted.contains("result: NOT JUDGED\n") && painted.contains("0 FAIL, ") && !painted.contains("Select a finding"), "{painted}");
    assert!(ctx.read_response(first).is_none(), "no row of a finding");
    button(&ctx, &mut window, "Show findings");
    let painted = words(&ctx, &mut window);
    let whole = "result: NOT JUDGED (each check that did not run is named in the list)\n";
    for want in [whole, "part.nc - 0 FAIL, ", "Select a finding", "Hide findings\n"] {
        assert!(painted.contains(want), "{want:?}:\n{painted}");
    }
    // The card is in the view, over the button, and a row of it selects.
    let (view, row) = (view(&ctx), ctx.read_response(first).expect("a row").rect);
    let turn = place(&ctx, &mut window, "Hide findings");
    assert!(view.contains_rect(row) && row.bottom() < turn.top() && row.right() < view.center().x, "{row:?} {turn:?} {view:?}");
    let pos = row.center();
    let press = |pressed| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
    for events in [vec![Event::PointerMoved(pos)], vec![press(true)], vec![press(false)], vec![Event::PointerGone]] {
        frame(&ctx, &mut window, events);
    }
    assert_eq!(window.model().and_then(camcraft_simview::viewer::Model::selected), Some(0));
    button(&ctx, &mut window, "Hide findings");
    let painted = words(&ctx, &mut window);
    assert!(painted.contains("Show findings\n") && !painted.contains(whole), "{painted}");
    assert!(ctx.read_response(first).is_none(), "closed again");
    // A failed check opens them at the start, at its first failure.
    let (ctx, mut window) = open(loaded("layout-failed.nc", "G0 Z10.\nG0 X350.\n"));
    let painted = words(&ctx, &mut window);
    assert!(painted.contains("result: FAILED\n") && painted.contains("Hide findings\n"), "{painted}");
    let fail = window.model().expect("done").findings().iter().position(|f| f.kind == Kind::Fail).expect("a failure");
    assert!(window.drawn_findings().contains(&fail), "{fail} is not in {:?}", window.drawn_findings());
}

#[test]
fn a_failed_check_has_its_findings_open_in_the_first_frame_that_shows_the_result() {
    let model = loaded("layout-first.nc", "G0 Z10.\nG0 X350.\n");
    let mut window = Window::new("part.nc".to_owned(), Job::spawn(move || Ok(model)));
    let ctx = egui::Context::default();
    // The first frame that shows the result has the findings: the user waits for no later frame.
    let first = (0..2000).find_map(|_| {
        let painted = words(&ctx, &mut window);
        if !painted.contains("result: FAILED\n") {
            std::thread::sleep(Duration::from_millis(5));
        }
        painted.contains("result: FAILED\n").then_some(painted)
    });
    let first = first.expect("the check ends");
    assert!(first.contains("Hide findings\n") && first.contains("Select a finding"), "{first}");
    let fail = window.model().expect("done").findings().iter().position(|f| f.kind == Kind::Fail).expect("a failure");
    assert!(window.drawn_findings().contains(&fail), "{fail} is not in {:?}", window.drawn_findings());
}

#[test]
fn a_click_on_a_marked_line_opens_the_findings_at_its_finding() {
    // Four rapids down into the stock: eight failures, on the lines 14 to 24.
    let (ctx, mut window) = open(loaded("layout-line.nc", &dives(4, 10)));
    // At the start the card is at the first failure, and the last one is not in its rows.
    let last = window.model().expect("done").findings().iter().rposition(|f| f.kind == Kind::Fail).expect("a failure");
    assert!(!window.drawn_findings().contains(&last), "{last} is in {:?}", window.drawn_findings());
    button(&ctx, &mut window, "Hide findings");
    assert!(words(&ctx, &mut window).contains("Show findings\n"));
    let pos = ctx.read_response(Id::unique(("sim-line", 24_usize))).expect("line 24").rect.center();
    let press = |pressed| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
    for events in [vec![Event::PointerMoved(pos)], vec![press(true)], vec![press(false)], vec![Event::PointerGone], Vec::new()] {
        frame(&ctx, &mut window, events);
    }
    let model = window.model().expect("done");
    assert_eq!((model.selected(), model.selected_line()), (Some(last), Some(24)));
    assert!(window.drawn_findings().contains(&last), "{last} is not in {:?}", window.drawn_findings());
    assert!(words(&ctx, &mut window).contains("Hide findings\n"));
}

#[test]
fn the_status_bar_keeps_its_height_when_its_sentences_take_two_rows() {
    // A warning, the sentence of the picture and the sentence of the machine:
    // more than one row of the bar at this width.
    let (ctx, mut window) = open(thick("layout-rows.nc", 0.5));
    for _ in 0..3 {
        frame(&ctx, &mut window, Vec::new());
    }
    let first = view(&ctx);
    let warning = starts(&ctx, &mut window, "The stock is not thicker than a cell");
    let machine = starts(&ctx, &mut window, "Machine vmc-tree.mch");
    assert!(machine.height() > 1.5 * warning.height(), "the sentence of the machine wraps: {machine:?} {warning:?}");
    // The two rows are in the bar, in full, and the bar is not higher than they need.
    assert!(machine.top() >= first.bottom() && machine.bottom() <= 750.0, "{machine:?} {first:?}");
    assert!(750.0 - first.bottom() < machine.height() + 12.0, "{first:?} {machine:?}");
    // The bar does not grow while the window is drawn again.
    for _ in 0..12 {
        frame(&ctx, &mut window, Vec::new());
    }
    assert_eq!(view(&ctx), first, "the view keeps its place");
    assert_eq!(starts(&ctx, &mut window, "Machine vmc-tree.mch"), machine);
}

#[test]
fn a_finding_that_is_selected_from_outside_opens_the_findings_at_its_row() {
    let (ctx, mut window) = open(loaded("layout-select.nc", ""));
    assert!(words(&ctx, &mut window).contains("Show findings\n"));
    // The last finding: it is under the rows that the card shows at first.
    let last = window.model().expect("done").findings().len() - 1;
    assert!(last > 5, "{last}");
    window.select(last);
    let painted = words(&ctx, &mut window);
    assert!(painted.contains("Hide findings\n") && window.drawn_findings().contains(&last), "{last} is not in {:?}:\n{painted}", window.drawn_findings());
    assert_eq!(window.model().and_then(camcraft_simview::viewer::Model::selected), Some(last));
}

#[test]
fn the_column_of_the_marks_is_as_wide_as_the_longest_mark_of_the_program() {
    // The characters of the longest mark, and the characters from the start
    // of the number of line 8 to the start of its code.
    let columns = |model: camcraft_simview::viewer::Model| {
        let chars = model.mark_chars();
        let (ctx, mut window) = open(model);
        let (number, code) = (place(&ctx, &mut window, " 8"), place(&ctx, &mut window, "G0 X-30. Y0. Z10."));
        let char_w = number.width() / 2.0;
        (chars, ((code.left() - number.left()) / char_w).round() as usize)
    };
    // No line is marked: the code starts two characters after the number.
    let report = camcraft_simview::check::report::Report::default();
    assert_eq!(columns(camcraft_simview::viewer::Model::new(&program(""), &report)), (0, 4));
    // A line that is not judged: the room of its mark and two characters more.
    assert_eq!(columns(loaded("layout-mark.nc", "")), ("NOT JUDGED".len(), 4 + "NOT JUDGED".len() + 2));
}

#[test]
fn a_long_file_name_in_the_status_bar_is_cut_and_leaves_room_for_the_sentences() {
    // The machine file of the tests under a name of 184 characters.
    let name = "long-machine-name-".repeat(10) + ".mch";
    let machine = std::fs::read_to_string(tree_mch()).expect("the machine file");
    let mut a = args(&tmp("layout-long.nc", &program("")), TOOLS);
    a.machine = Some(tmp(&name, &machine));
    let (ctx, mut window) = open(load(&a).expect("the inputs are good"));
    let painted = frame(&ctx, &mut window, Vec::new());
    let (_, cut) = painted.iter().find(|(t, _)| t.ends_with(&name)).unwrap_or_else(|| panic!("the name is not painted: {painted:?}"));
    assert!(cut.width() <= 180.5 && cut.height() < 20.0, "{cut:?}");
    // The sentence of the picture is on one row, at the left of the names.
    let said = starts(&ctx, &mut window, "Material only, not a check.");
    let unit = place(&ctx, &mut window, "mm");
    assert!(said.width() > 250.0 && said.height() < 20.0 && said.right() < unit.left(), "{said:?} {unit:?}");
    // The pointer on the cut name shows what it is, and then the name in
    // full. On a name that is not cut it shows what it is, and no more.
    let under = |window: &mut Window, at: egui::Pos2| {
        frame(&ctx, window, vec![Event::PointerMoved(at)]);
        // egui shows the text when the pointer is still for a time of its own clock.
        (0..90).map(|_| frame(&ctx, window, Vec::new())).last().unwrap_or_default()
    };
    let shown = under(&mut window, cut.center());
    assert!(shown.iter().any(|(t, _)| t == "The machine file") && shown.iter().filter(|(t, _)| t.ends_with(&name)).count() == 2, "{shown:?}");
    let shown = under(&mut window, unit.center());
    assert!(shown.iter().any(|(t, _)| t.starts_with("The unit of each length")) && shown.iter().filter(|(t, _)| t == "mm").count() == 1, "{shown:?}");
}

#[test]
fn a_view_with_no_room_for_a_card_has_the_picture_alone() {
    let (ctx, mut window) = open(loaded("layout-small.nc", ""));
    // Narrow: the listing keeps its least width, and under 200 points are left
    // for the view. Low: the view is wide, and under 160 points high inside its
    // edge. The top bar and the ribbon take 108 points of each height.
    for (size, narrow) in [(egui::vec2(420.0, 408.0), true), (egui::vec2(1100.0, 288.0), false)] {
        let mut painted = Vec::new();
        for _ in 0..4 {
            painted = frame_in(&ctx, &mut window, size, Vec::new());
        }
        let at = view(&ctx);
        let small = if narrow { at.width() < 200.0 && at.height() > 176.0 } else { at.width() > 216.0 && at.height() < 176.0 };
        assert!(small && at.width() > 100.0 && at.height() > 100.0, "{size:?}: {at:?}");
        let has = |head: &str| painted.iter().any(|(t, _)| t.starts_with(head));
        for card in ["X ", "Play", "Move 1 of 5", "result:", "Front", "Top"] {
            assert!(!has(card), "{size:?}: {card:?} is painted: {painted:?}");
        }
        assert!(ctx.read_response(Id::unique("sim-cube")).is_none(), "{size:?}: the view cube is drawn");
        // The top bar, the ribbon, the listing and the status bar stay.
        assert!(has("CamCraft Simulator") && has("Fit view") && has("G-code") && has("Material only, not a check."), "{size:?}: {painted:?}");
    }
    // With room again, the cards are back.
    let painted = words(&ctx, &mut window);
    assert!(painted.contains("Play\n") && painted.contains("Fit view\n") && painted.contains("result: NOT JUDGED\n"), "{painted}");
}

#[test]
fn the_tab_key_reaches_the_ribbon_the_view_and_its_controls_before_the_lines_of_the_program() {
    let (ctx, mut window) = open(loaded("layout-tab.nc", ""));
    let first_line = Id::unique(("sim-line", 1_usize));
    let mut before = Vec::new();
    for _ in 0..40 {
        frame(&ctx, &mut window, key(Key::Tab));
        match ctx.memory(|m| m.focused()) {
            Some(id) if id == first_line => break,
            Some(id) if before.last() != Some(&id) => before.push(id),
            _ => {}
        }
    }
    assert_eq!(ctx.memory(|m| m.focused()), Some(first_line), "the listing is reached: {before:?}");
    // The four buttons of the ribbon, then the view and its cube.
    let ribbon = ["Toolpath", "Machine", "Findings", "Fit view"].map(|name| Id::unique(("sim-ribbon", name)));
    assert_eq!(before[..4], ribbon, "{before:?}");
    assert_eq!(before[4..6], [Id::unique("sim-picture"), Id::unique("sim-cube")], "{before:?}");
    // Then Play, the two steps, the slider, the four speeds and the result,
    // and the one row of the tool list.
    assert_eq!(before.len(), 16, "{before:?}");
    assert_eq!(before[15], row_id(1), "{before:?}");
}
