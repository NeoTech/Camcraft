//! The cards over the 3D view (#9456): where the tool is, the eye, the
//! playhead, the notes of the view, and the result of the check with its
//! findings. Each card takes the pointer, so that a drag or a scroll on it
//! does not turn the eye.
//! Provenance: our own layout over egui's child UIs and frames.

use egui::text::LayoutJob;
use egui::{Align, Button, Direction, Id, Layout, Margin, Rect, RichText, Role, Sense, Stroke, StrokeKind, TextFormat, TextStyle, Ui, UiBuilder, WidgetInfo, pos2, vec2};

use super::super::{Kind, View, file_of, findings, ink, result_kind, weak};
use super::{Notes, Scene};
use crate::playback::{FACTORS, Motion, Playback, SPEED};
use crate::viewer::Model;

/// The room between a card and the edge of the view, and between two cards.
const INSET: f32 = 8.0;
const GAP: f32 = 6.0;
/// The least room in the view that the cards are shown in.
const ROOM_MIN: egui::Vec2 = vec2(200.0, 160.0);
/// The most width of the card of the playhead, of the checks and of the
/// notes, and the least width of the card of the notes.
const PLAY_W: f32 = 620.0;
const CHECKS_W: f32 = 340.0;
const NOTES_W: f32 = 340.0;
const NOTES_MIN: f32 = 150.0;
/// The least height that the card of the checks has room for.
const CHECKS_MIN: f32 = 180.0;
/// The width of one speed button, and the least width of the slider.
const SPEED_W: f32 = 34.0;
const SLIDER_MIN: f32 = 40.0;

/// The frame of a card: the fill of a panel, on which each ink of the look reads.
fn frame(ui: &Ui) -> egui::Frame {
    let visuals = ui.visuals();
    egui::Frame::new()
        .fill(visuals.panel_fill)
        .stroke(visuals.window_stroke())
        .corner_radius(visuals.window_corner_radius)
        .inner_margin(Margin::symmetric(10, 8))
}

/// A UI over the picture, in `max`. It takes the pointer, and no focus. Its
/// id is its own: the card of the notes comes and goes, and the id of a
/// control in another card does not change with it, so the focus and a drag
/// stay with their control.
fn over(ui: &mut Ui, salt: &'static str, max: Rect, layout: Layout) -> Ui {
    ui.new_child(UiBuilder::new().scope_id(Id::unique(salt)).max_rect(max).layout(layout).sense(Sense::CLICK | Sense::DRAG))
}

/// A card in `max`, which `layout` fills from one of its corners. Gives the
/// place that the card took.
fn card(ui: &mut Ui, salt: &'static str, max: Rect, layout: Layout, add: impl FnOnce(&mut Ui)) -> Rect {
    let mut place = over(ui, salt, max, layout);
    frame(&place).show(&mut place, add).response.rect
}

/// The height of a button.
fn control_height(ui: &Ui) -> f32 {
    (ui.text_style_height(&TextStyle::Button) + 2.0 * ui.spacing().button_padding.y).max(ui.spacing().interact_size.y)
}

/// The width of `text` on one line.
fn wide(ui: &Ui, text: &str, style: &TextStyle) -> f32 {
    ui.painter().layout_no_wrap(text.to_owned(), style.resolve(ui.style()), ui.visuals().text_color()).size().x
}

pub(super) fn show(ui: &mut Ui, area: Rect, path: &str, model: &mut Model, view: &mut View, notes: &Notes) {
    let room = area.shrink(INSET);
    if room.width() < ROOM_MIN.x || room.height() < ROOM_MIN.y {
        // A view this small has no room for a card.
        return;
    }
    if view.to_finding.is_some() {
        // A click on a marked line selected a finding: show it.
        view.checks = Some(true);
    }
    let Some(playback) = model.playback_mut() else { return };
    // The cards of the left side are the tool, the checks and the result
    // button. Those of the right side are the eye and the notes.
    let tool = position(ui, room, playback);
    let fit = eye(ui, room, playback, &mut view.scene);
    let play = transport(ui, room, playback);
    if view.checks.is_none() {
        // At the start, a failed check shows its findings at the first
        // failure. Each other result leaves the view free: the button has it.
        let failed = result_kind(model) == Kind::Fail;
        view.checks = Some(failed);
        if failed {
            view.to_finding = model.findings().iter().position(|f| f.kind == Kind::Fail);
        }
    }
    let open = view.checks == Some(true);
    let (result, clicked) = badge(ui, room, play, model, open);
    if clicked {
        view.checks = Some(!open);
        ui.ctx().request_repaint();
    }
    if !notes.is_empty() {
        // Under the card of the eye, in the width that the left side leaves,
        // and over the card of the playhead.
        let width = (room.width() - GAP - CHECKS_W.max(result.width())).clamp(NOTES_MIN.min(room.width()), NOTES_W);
        let max = Rect::from_min_max(pos2(room.right() - width, fit.bottom() + GAP), pos2(room.right(), result.top().min(play.top()) - GAP));
        card(ui, "sim-notes", max, Layout::top_down(Align::Min), |ui| {
            ui.set_min_width(ui.available_width());
            for (colour, text) in notes {
                ui.label(RichText::new(text).small().color(*colour));
            }
        });
    }
    if open {
        // Under the card of the tool where the view is high enough.
        let top = (tool.bottom() + GAP).min(result.top() - GAP - CHECKS_MIN).max(room.top());
        let max = Rect::from_min_max(pos2(room.left(), top), pos2(room.left() + CHECKS_W.min(room.width()), result.top() - GAP));
        card(ui, "sim-checks", max, Layout::bottom_up(Align::Min), |ui| {
            ui.set_min_width(ui.available_width());
            // The head of the listing has the path: the card names the file.
            findings::card(ui, &file_of(path), model, view);
        });
    }
}

/// A number of the readout: three places, and no minus before a zero.
fn number(value: f64) -> String {
    let value = if value.abs() < 0.0005 { 0.0 } else { value };
    format!("{value:>10.3}")
}

/// A feed or a diameter: three places at most, with no zero at its end. A
/// feed in inches a minute is not a round number of mm.
fn rounded(value: f64) -> String {
    format!("{value:.3}").trim_end_matches('0').trim_end_matches('.').to_owned()
}

/// The card of the tool: where its tip is in the work offset of the move,
/// in mm, and the tool and the feed of the move.
fn position(ui: &mut Ui, room: Rect, playback: &Playback) -> Rect {
    let Some(readout) = playback.readout() else { return Rect::from_min_size(room.min, vec2(0.0, 0.0)) };
    let tool = format!("T{}, {} mm{}", readout.tool, rounded(readout.diameter), if readout.ball { " ball" } else { "" });
    let feed = match readout.motion {
        Some(Motion::Rapid) => "rapid".to_owned(),
        Some(Motion::Feed(Some(feed))) => format!("{} mm/min", rounded(feed)),
        Some(Motion::Feed(None)) => "not stated".to_owned(),
        None => "-".to_owned(),
    };
    // Each row with what it is: the text under the pointer, and for a screen reader.
    let tip = format!("Where the tool tip is in {}, in mm.", readout.offset);
    let mut rows: Vec<(&str, String, &str)> = ["X", "Y", "Z"].into_iter().zip(readout.tip.map(number)).map(|(name, value)| (name, value, tip.as_str())).collect();
    if readout.index_a != 0.0 {
        rows.push(("A", number(readout.index_a), "The A index of the part, in degrees."));
    }
    rows.push(("Tool", format!("  {tool}"), "The tool of the move at the playhead."));
    rows.push(("Feed", format!("  {feed}"), "The feed of the move at the playhead."));
    card(ui, "sim-position", room, Layout::top_down(Align::Min), |ui| {
        let font = TextStyle::Monospace.resolve(ui.style());
        let (dim, plain) = (weak(ui.visuals()), ui.visuals().text_color());
        for (name, value, about) in rows {
            let mut job = LayoutJob::default();
            job.append(&format!("{name:<4}"), 0.0, TextFormat::simple(font.clone(), dim));
            job.append(&value, 0.0, TextFormat::simple(font.clone(), plain));
            ui.label(job).on_hover_text(about);
        }
    })
}

/// The card of the eye: fit it, and show the machine or not.
fn eye(ui: &mut Ui, room: Rect, playback: &Playback, scene: &mut Scene) -> Rect {
    card(ui, "sim-eye", room, Layout::top_down(Align::Max), |ui| {
        // The row runs from the right, as the card does.
        ui.horizontal(|ui| {
            if ui.button("Fit view").clicked() {
                scene.camera = None;
            }
            if playback.machine().is_ok() {
                let mut shown = !scene.no_machine;
                ui.checkbox(&mut shown, "Machine");
                scene.no_machine = !shown;
            }
        });
    })
}

/// The card of the playhead, in the middle of the lower edge.
fn transport(ui: &mut Ui, room: Rect, playback: &mut Playback) -> Rect {
    let max = Rect::from_center_size(room.center(), vec2(room.width().min(PLAY_W), room.height()));
    card(ui, "sim-play", max, Layout::bottom_up(Align::Min), |ui| {
        ui.set_min_width(ui.available_width());
        // The card fills from its lower edge: the lowest part, which says
        // where the playhead is, is the first. It has a scope of its own: on
        // one line or on two it takes one id of the card, and the controls
        // over it keep theirs.
        ui.scope(|ui| caption(ui, playback));
        let row = vec2(ui.available_width(), control_height(ui));
        ui.allocate_ui_with_layout(row, Layout::left_to_right(Align::Center), |ui| controls(ui, playback));
    })
}

fn controls(ui: &mut Ui, playback: &mut Playback) {
    let mut by_hand = false;
    let playing = playback.transport.playing();
    if ui.button(if playing { "Pause" } else { "Play" }).clicked() {
        if playing { playback.transport.pause() } else { playback.transport.play() }
        by_hand = true;
    }
    if ui.button("Step back").clicked() {
        playback.transport.step_back();
        by_hand = true;
    }
    if ui.button("Step forward").clicked() {
        playback.transport.step_forward();
        by_hand = true;
    }
    // The slider takes the width that the speed buttons leave.
    let gap = ui.spacing().item_spacing.x;
    let speeds = FACTORS.len() as f32 * (SPEED_W + gap);
    ui.spacing_mut().slider_width = (ui.available_width() - speeds).max(SLIDER_MIN);
    let mut position = playback.transport.position();
    let slider = egui::Slider::new(&mut position, 0.0..=playback.transport.total() as f64).show_value(false);
    if ui.add(slider).on_hover_text("Scrub through the moves").changed() {
        playback.transport.scrub(position);
        by_hand = true;
    }
    for factor in FACTORS {
        let chosen = playback.transport.factor() == factor;
        let size = vec2(SPEED_W, ui.available_height());
        if ui.add_sized(size, Button::selectable(chosen, format!("x{factor}"))).on_hover_text("Speed of the playback").clicked() {
            playback.transport.set_factor(factor);
        }
    }
    if by_hand {
        playback.clear_note();
    }
}

/// Where the playhead is and how fast it runs: on one line where the two
/// have room, else on two.
fn caption(ui: &mut Ui, playback: &Playback) {
    let (at, total) = (playback.transport.at(), playback.transport.total());
    let here = match playback.line() {
        Some(line) => format!("Move {} of {total}, line {line}", at + 1),
        None => format!("End of {total} moves"),
    };
    let here = match playback.index_a(at) {
        0.0 => here,
        a => format!("{here}, the part turned to A{a}"),
    };
    let rate = format!("{} mm of path a second, not machine time", SPEED * f64::from(playback.transport.factor()));
    let room = wide(ui, &here, &TextStyle::Body) + wide(ui, &rate, &TextStyle::Small) + 2.0 * ui.spacing().item_spacing.x;
    let rate = RichText::new(rate).small().color(weak(ui.visuals()));
    if room <= ui.available_width() {
        let row = vec2(ui.available_width(), ui.text_style_height(&TextStyle::Body));
        ui.allocate_ui_with_layout(row, Layout::right_to_left(Align::Center), |ui| {
            ui.label(rate);
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| ui.label(here));
        });
    } else {
        ui.label(rate);
        ui.label(here);
    }
}

/// The result of the check on a button that opens and closes the card of
/// the checks. It is at the left of the card of the playhead where it and
/// the open card of the checks over it have room there, else over the card
/// of the playhead: the open checks then lie on no other card. Gives its
/// place, and whether it was clicked.
fn badge(ui: &mut Ui, room: Rect, play: Rect, model: &Model, open: bool) -> (Rect, bool) {
    let verdict = model.verdict();
    // `result: FAILED`, without the words in brackets: the card has them.
    let short = verdict.split(" (").next().unwrap_or(verdict);
    let counts = format!("{} FAIL, {} NOT JUDGED", model.fail_count(), model.not_judged_count());
    let turn = if open { "Hide findings" } else { "Show findings" };
    let visuals = ui.visuals().clone();
    let padding = ui.spacing().button_padding.x;
    let gap = ui.spacing().item_spacing.x;
    let texts = wide(ui, short, &TextStyle::Button) + wide(ui, &counts, &TextStyle::Small) + wide(ui, turn, &TextStyle::Small);
    // The two gaps between the three texts, the padding, and the frame.
    let width = texts + 2.0 * (padding + gap) + 6.0;
    let (width, height) = (width.min(room.width()), control_height(ui) + 4.0);
    let beside = play.left() - GAP - room.left() >= width.max(CHECKS_W);
    let bottom = if beside { room.bottom() } else { play.top() - GAP };
    let place = Rect::from_min_size(pos2(room.left(), bottom - height), vec2(width, height));
    let result = ink(&visuals, result_kind(model));
    let text = (RichText::new(short).color(result), RichText::new(counts.as_str()).small(), RichText::new(turn).small());
    // The look of a card: each ink of the look reads on its fill.
    let button = Button::new(text).gap(gap).fill(visuals.panel_fill).stroke(visuals.window_stroke()).corner_radius(visuals.window_corner_radius);
    let mut at = over(ui, "sim-badge", place, Layout::centered_and_justified(Direction::TopDown));
    let response = at.add(button).on_hover_text("Show or hide the findings of the check");
    response.widget_info(|| WidgetInfo::selected(Role::Button, true, open, format!("{verdict} {counts}. {turn}")));
    if response.hovered() || response.has_focus() {
        // A fill and a frame of its own take the marks of egui away: show
        // the pointer and the focus on a second frame.
        let stroke = Stroke::new(if response.has_focus() { 2.0 } else { 1.0 }, visuals.text_color());
        at.painter().rect_stroke(response.rect, visuals.window_corner_radius, stroke, StrokeKind::Inside);
    }
    (place, response.clicked())
}
