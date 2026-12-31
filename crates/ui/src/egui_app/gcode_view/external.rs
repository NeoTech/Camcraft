//! #2221: follow the NC playhead in the same G-code table as a post.
//! Provenance: the native G-code viewer's line, syntax and click contracts.
use egui::{Context, Id, ScrollArea, Ui};
use std::cell::Cell;

use super::super::{gcode_highlight, layout, window_chrome};
use crate::play_inspect::{Paths, Tool};
use crate::{
    nc::{self, Playback},
    state::State,
};

pub(super) fn show(ctx: &Context, state: &mut State) {
    let (Some(play), Some(sim)) = (&mut state.nc.play, &state.sim) else { return };
    let _span = crate::frame_cost::span("ui/nc.listing");
    if play.pin.is_some_and(|(_, at)| sim.t != at) {
        play.pin = None;
    }
    let current = play.line(sim.t);
    if let Some(line) = current {
        play.view.line = line - 1;
    }
    if !play.view.open {
        play.last_line = None;
        return;
    }
    let title = format!("G-code - {}", play.view.path.file_name().unwrap_or_default().to_string_lossy());
    let mut open = true;
    let mut toggle = false;
    let mut issues = false;
    let mut map = false;
    let jump = Cell::new(None);
    let screen = ctx.content_rect();
    let width = 380.0_f32.min(screen.width() * 0.55);
    let at = egui::pos2(screen.right() - width - 28.0, screen.top() + 136.0);
    window_chrome::window(ctx, title)
        .id(Id::unique("nc-gcode-viewer"))
        .default_pos(at)
        .default_size([width, (screen.height() * 0.55).min(500.0)])
        .open(&mut open)
        .show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.strong(&play.control);
                ui.weak("·");
                if let Some(line) = current {
                    ui.monospace(format!("Line {line}"));
                } else {
                    ui.weak("Playback link");
                }
                issues =
                    layout::kit_button(ui, !play.rows.is_empty(), false, format!("Issues · {}", play.rows.len())).clicked();
                if play.turning {
                    let name = if state.inspect.map.open { "Hide map" } else { "Path map" };
                    map = layout::kit_button(ui, true, true, name)
                        .on_hover_text("Open this tool section. Click or drag along a visible path to seek.")
                        .clicked();
                }
            });
            ui.horizontal_wrapped(|ui| {
                if layout::kit_checkbox(ui, &mut play.follow, "Follow").changed() {
                    play.last_line = None;
                }
                layout::kit_checkbox(ui, &mut play.show_models, "Models")
                    .on_hover_text("Show project solids over the cut. They can cover a groove or gouge.");
                if layout::kit_checkbox(ui, &mut play.scene.visible, "Paths")
                    .on_hover_text("Show toolpaths. Choose the current operation or all paths in Display > Playback options.")
                    .changed() && state.inspect.paths == Paths::Hidden {
                    state.inspect.paths = Paths::Normal;
                }
                if play.turning && play.scene.visible {
                    let mut current_only = state.inspect.paths == Paths::Current;
                    if layout::kit_checkbox(ui, &mut current_only, "Current only")
                        .on_hover_text("Limit the lines to the active tool section. Other sections are still simulated and checked.")
                        .changed()
                    {
                        state.inspect.paths = if current_only { Paths::Current } else { Paths::Normal };
                    }
                    let mut one = state.inspect.paths == Paths::Move;
                    if layout::kit_checkbox(ui, &mut one, "One move")
                        .on_hover_text("Show only the active feed or rapid in 3D. The path map still covers the tool section.")
                        .changed()
                    {
                        state.inspect.paths = if one { Paths::Move } else { Paths::Normal };
                    }
                }
                if let Some(visible) = &mut play.scene.insert_bodies {
                    let mut on = *visible && state.inspect.tool != Tool::Hidden;
                    if layout::kit_checkbox(ui, &mut on, "Tool body")
                        .on_hover_text("Include the turning insert and its holder in the playback view. The cutting-only view shows just the insert.")
                        .changed() {
                        *visible = on;
                        if on && state.inspect.tool == Tool::Hidden {
                            state.inspect.tool = Tool::Complete;
                        }
                    }
                }
                if let Some(dev) = &play.report.deviation {
                    let mut checked = play.judged;
                    toggle = layout::kit_checkbox(ui, &mut checked, "Deviate")
                        .on_hover_text(format!(
                            "Final stock · maximum gouge {:.3} mm · tolerance {:.3} mm",
                            dev.max_gouge, play.report.tol
                        ))
                        .changed();
                } else {
                    ui.weak("No target · unjudged");
                }
            });
            if play.judged
                && let Some(dev) = &play.report.deviation
            {
                ui.label(format!("Final stock · rest {:.3} mm · gouge {:.3} mm", dev.max_rest, dev.max_gouge))
                    .on_hover_text(format!("Maximum deviations on a {:.3} mm grid · tolerance {:.3} mm", dev.cell, dev.tol));
            }
            if play.turning {
                flagged_blocks(ui, play, sim.t, current, &jump);
            }
            listing(ui, play, current, &jump);
        });
    play.view.open = open;
    play.last_line = current;
    if map {
        use crate::egui_app::display_menu::playback;
        playback::pick(state, playback::MAP);
        ctx.request_repaint();
    }
    if let Some(row) = jump.get() {
        nc::jump(state, row + 1);
        ctx.request_repaint();
    }
    if toggle {
        nc::toggle_deviate(state);
    }
    if issues {
        state.issues_view.ask("NC file");
    }
}

/// Keep stock contact, unknowns and machine limits distinct. The timeline
/// stops at a source block, never a purported point of impact.
fn flagged_blocks(ui: &mut Ui, play: &mut Playback, t: f64, current: Option<usize>, jump: &Cell<Option<usize>>) {
    use crate::nc::flags::{Risk, label};
    let palette = crate::egui_app::theme::current();
    let flags = &mut play.flags;
    if !flags.timed.is_empty() {
        ui.horizontal_wrapped(|ui| {
            for (reverse, word) in [(true, "Previous flag"), (false, "Next flag")] {
                let mark = flags.next(t, reverse, true);
                if let Some(m) = mark
                    && layout::kit_button(ui, true, true, word)
                        .on_hover_text(format!("L{} · {:.3} s · first timed move of the flagged block. Wraps at either end.", m.line, m.time))
                        .clicked()
                {
                    jump.set(m.line.checked_sub(1));
                }
            }
            layout::kit_checkbox(ui, &mut flags.pause, "Pause at flags")
                .on_hover_text("Stop at the first timed move of each flagged block, including unchecked moves and limits. See Issues for untimed warnings.");
        });
    }
    if let Some(line) = current
        && let Some((indices, count)) = flags.on_line(line)
        && let Some(finding) = indices.first().and_then(|&i| play.report.findings.get(i))
    {
        let ink = if Risk::of(finding.kind) == Risk::Contact { palette.bad_ink } else { palette.warn_ink };
        let detail = if count > 1 { " · multiple moves" } else if count == 0 { " · no move" } else { "" };
        let extra = if indices.len() > 1 { format!(" +{}", indices.len() - 1) } else { String::new() };
        ui.colored_label(ink, format!("L{line} · {}{extra}{detail}", label(finding.kind)))
            .on_hover_ui(|ui| {
                for &id in indices.iter().take(5) {
                    if let Some(f) = play.report.findings.get(id) {
                        ui.label(&f.message);
                    }
                }
                ui.weak("A flag identifies a source block. Open Issues for all findings.");
            });
    } else if !flags.timed.is_empty() {
        ui.weak(format!("{} flagged blocks · marks show block starts", flags.timed.len()));
    }
    ui.colored_label(palette.warn_ink, "Holder and fixture clearance unverified")
        .on_hover_text("Lathe stock checks use sampled cutting footprints. A visible body or jaw does not establish clearance.");
}

/// Only build syntax jobs for the visible slice of the original file.
/// The shared table supplies its own margins around that slice. Reserve
/// every omitted row's height so wheel and thumb positions stay stable.
fn listing(ui: &mut Ui, play: &Playback, current: Option<usize>, jump: &Cell<Option<usize>>) {
    let n = play.ranges.len();
    let row_h = solidcraft_ui_kit::table_row_height();
    let mut area = ScrollArea::vertical().id_salt("nc-lines").auto_shrink([false, false]);
    let row = current.and_then(|i| i.checked_sub(1));
    if play.follow
        && current != play.last_line
        && let Some(index) = row
    {
        let height = ui.available_height();
        let y = row_h * (index as f32 + 0.5) - 0.5 * height;
        area = area.vertical_scroll_offset(y.clamp(0.0, (row_h * n as f32 - height).max(0.0)));
    }
    area.show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        let top = ui.min_rect().top();
        let start = (((ui.clip_rect().top() - top) / row_h).max(0.0) as usize).saturating_sub(2).min(n);
        let end = ((((ui.clip_rect().bottom() - top) / row_h).max(0.0) as usize).saturating_add(2)).clamp(start, n);
        ui.add_space(start as f32 * row_h);
        let rows = (start..end).map(|i| (i, &play.view.program[play.ranges[i].clone()]));
        super::table_rows(ui, n, row, rows, jump, |ui, _, line| {
            gcode_highlight::row_job(ui, line, &gcode_highlight::tokenize(line), false)
        });
        ui.add_space((n - end) as f32 * row_h);
    });
}
