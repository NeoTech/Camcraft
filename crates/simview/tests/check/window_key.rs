//! #9456: the key to the lines of the path in the ribbon, in a plain egui
//! context: a sample of each kind of line in the pens of the path, with its
//! name. Run with `cargo test -p camcraft-simview --features window`.
//!
//! Gate map: covers camcraft-simview src/window/ribbon.rs and src/window/scene/path.rs.
//!
//! Provenance: our own tests over our own fixtures.

use camcraft_simview::playback::Stage;
use egui::{Event, Id, Rect, Shape};

use super::playback::loaded;
use super::window_path::{Line, dark_under, key_lines, lines, shapes};
use super::window_playback::{button, drawn, frame, open, place};
use super::window_ribbon::texts;

/// The lower edge of the top bar, and of the ribbon under it.
const BAR: f32 = 36.0;
const RIBBON: f32 = 36.0 + 72.0;

#[test]
fn the_key_of_the_ribbon_names_the_two_kinds_of_line_in_the_pens_of_the_path() {
    let (ctx, mut window) = open(loaded("key-places.nc", ""));
    drawn(&ctx, &mut window, 0);
    let all = shapes(&ctx, &mut window);
    // The key is the last group of the ribbon, at the right of the last button.
    let (feed, rapid, group) = (place(&ctx, &mut window, "Feed"), place(&ctx, &mut window, "Rapid"), place(&ctx, &mut window, "Path lines"));
    let last = ctx.read_response(Id::unique(("sim-ribbon", "Fit view"))).expect("the last button").rect;
    for text in [feed, rapid, group] {
        assert!(text.left() > last.right() && text.top() >= BAR && text.bottom() <= RIBBON, "{text:?}");
    }
    assert!(feed.bottom() <= rapid.top() && rapid.bottom() <= group.top(), "{feed:?} {rapid:?} {group:?}");
    // A whole line at the left of "Feed", and a dashed line at the left of
    // "Rapid": each in the pen of a move of its kind that is done.
    let samples = key_lines(&all);
    let level = |line: &Line, text: Rect| line.points.iter().all(|at| (at.y - text.center().y).abs() < 1.5 && at.x < text.left() && at.x > last.right());
    let (whole, dashes): (Vec<&Line>, Vec<&Line>) = samples.iter().partition(|line| !line.dash);
    assert!(whole.len() == 1 && !whole[0].rapid && whole[0].stage == Stage::Done && level(whole[0], feed), "{samples:?} by {feed:?}");
    assert!(dashes.len() >= 2 && dashes.iter().all(|line| line.rapid && line.stage == Stage::Done && level(line, rapid)), "{samples:?} by {rapid:?}");
    // Each sample has the dark line of the path under it.
    assert!(samples.iter().all(|line| dark_under(&all, line).is_some()), "{samples:?}");
    // One rule is between the last button and the key, as between each two groups.
    let rule = |shape: &&Shape| matches!(shape, Shape::LineSegment { points, .. } if points[0].x == points[1].x && points[0].x > last.right() && points[0].x < whole[0].points[0].x && points[0].y.min(points[1].y) >= BAR && points[0].y.max(points[1].y) <= RIBBON);
    assert_eq!(all.iter().filter(rule).count(), 1, "the rule between {last:?} and the key");
    // The samples are no lines of the path: the path is in the view.
    assert!(!lines(&all).is_empty() && lines(&all).iter().all(|line| line.points.iter().all(|at| at.y >= RIBBON)));
    // The pointer on the key shows that the path is not a result, after the time of egui's own clock.
    frame(&ctx, &mut window, vec![Event::PointerMoved(feed.center())]);
    let shown = (0..90).map(|_| frame(&ctx, &mut window, Vec::new())).last().unwrap_or_default();
    assert!(shown.iter().any(|(text, _)| text == "The path shows where the tool goes. It is not a result of the check."), "{shown:?}");
    frame(&ctx, &mut window, vec![Event::PointerGone]);
    // With the path off the key is not there, and it comes back with the path.
    button(&ctx, &mut window, "Toolpath");
    let off = shapes(&ctx, &mut window);
    assert!(key_lines(&off).is_empty() && lines(&off).is_empty(), "no sample and no path");
    for text in ["Feed\n", "Rapid\n", "Path lines\n"] {
        assert!(!texts(&off).contains(text), "{text:?} is painted with the path off:\n{}", texts(&off));
    }
    button(&ctx, &mut window, "Toolpath");
    let on = shapes(&ctx, &mut window);
    assert!(texts(&on).contains("Feed\n") && texts(&on).contains("Path lines\n") && key_lines(&on).len() == samples.len());
}
