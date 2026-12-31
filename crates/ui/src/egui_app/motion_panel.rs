//! Inspect and scrub a projection of the actual playback tape.
//! Provenance: our simulation cursor, theme and embedded operation viewer.
//! The projection does not move the stock or draw a contact envelope.

use crate::egui_app::{
    layout::{Look, Seg, kit_checkbox, kit_segments},
    shell, theme,
};
use crate::play_inspect::map::{self, Layers, Plane, Scope, Trace};
use crate::state::State;
use camcraft_app::geometry::Point3;
use egui::{Align2, FontId, Pos2, Rect, Stroke, Ui, vec2};

#[derive(Clone, Copy)]
struct Pick {
    move_index: usize,
    time: f64,
    distance: f32,
}

struct Display<'a> {
    hot: Option<usize>,
    time: f64,
    layers: Layers,
    flags: Option<&'a crate::nc::flags::Flags>,
}

fn destination(hit: Option<Pick>, clicked: bool, held: bool, total: f64) -> Option<f64> {
    let at = hit?.time;
    (clicked && !held && total.is_finite() && (0.0..=total).contains(&at)).then_some(at)
}

fn jump(st: &mut State, at: f64) {
    if crate::play_precalc::holds_playhead(st) {
        return;
    }
    if let Some(sim) = &mut st.sim {
        sim.t = at;
        sim.playing = false;
        if let Some(play) = &mut st.nc.play {
            play.pin = None;
            play.last_line = None;
        }
    }
}

pub(super) fn draw(ui: &Ui, st: &mut State, pane: Rect) {
    let Some(sim) = st.sim else { return };
    let sc = shell::cached_script(st);
    let nc = st.nc.play.is_some();
    let pinned = st.nc.play.as_ref().is_some_and(|p| p.pinned_off_move(sim.t));
    let flags = st.nc.play.as_ref().filter(|p| p.turning).map(|p| &p.flags);
    let held = crate::play_precalc::holds_playhead(st);
    let mut close = false;
    let mut target = None;
    let v = &mut st.inspect.map;
    let width = (pane.width() * 0.50).min(pane.width() - 32.).clamp(220., 440.);
    let height = (pane.height() * 0.45).min(pane.height() - 221.).clamp(94., 350.);
    egui::Area::new(egui::Id::unique("playback-motion-map"))
        .order(egui::Order::Foreground)
        .default_pos(pane.min + vec2(12., 12.))
        .constrain_to(pane)
        .movable(true)
        .show(ui.ctx(), |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                ui.set_width(width);
                ui.horizontal(|ui| {
                    ui.strong(super::MAP)
                        .on_hover_text("Program coordinates before any display rotation. Drag the title to move.");
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        close = ui.button("Close map").clicked();
                    });
                });
                if close {
                    return;
                }
                let Some(i) = map::index(&sc, sim.t) else {
                    ui.weak("No timed moves");
                    return;
                };
                let Some(trace) = v.cache.get(&sc, i) else {
                    ui.weak("Path unavailable");
                    return;
                };
                ui.horizontal_wrapped(|ui| {
                    let opts = [
                        Seg::new(None, "Auto"),
                        Seg::new(Some(Plane::Xz), "XZ"),
                        Seg::new(Some(Plane::Yz), "YZ"),
                        Seg::new(Some(Plane::Xy), "XY"),
                    ];
                    kit_segments(ui, "Projection plane", &mut v.plane, &opts, Look::Inline);
                    kit_checkbox(ui, &mut v.full, "Full travel")
                        .on_hover_text("Fit all travel for this operation, including approaches.");
                });
                let layers = &mut v.layers;
                let plane = v.plane.unwrap_or(if nc { Plane::Xz } else { trace.auto });
                ui.horizontal_wrapped(|ui| {
                    kit_checkbox(ui, &mut layers.feeds, "Feeds")
                        .on_hover_text("Programmed feed moves, including plunges. A feed can pass through air.");
                    kit_checkbox(ui, &mut layers.rapids, "Rapids")
                        .on_hover_text("Dashed rapid moves within the operation.");
                    if trace.has_connections {
                        kit_checkbox(ui, &mut layers.connections, "Connections")
                            .on_hover_text("Transfers between operations. Each bend follows the playback clock.");
                    }
                    kit_checkbox(ui, &mut layers.points, "Points")
                        .on_hover_text("Snap to move starts and ends. Start points take priority at shared ends.");
                });
                ui.horizontal_wrapped(|ui| {
                    let ranges = [
                        Seg::new(Scope::All, "All"),
                        Seg::new(Scope::Past, "To tip"),
                        Seg::new(Scope::Ahead, "From tip"),
                        Seg::new(Scope::Active, "Active"),
                    ];
                    kit_segments(ui, "Map range", &mut layers.scope, &ranges, Look::Inline);
                    let scope = if trace.partial { "Window" } else { "Op" };
                    ui.weak(format!("{scope} {} · move {}", trace.op + 1, i + 1));
                });
                let frame = sc.at(sim.t);
                let tip = frame.pos;
                let dwell = matches!(frame.readout, camcraft_app::sim::Readout::Dwell(_));
                let hot = (!dwell && !pinned).then_some(i);
                let Some(view) = View::fit(trace, plane, v.full || !layers.feeds) else {
                    ui.weak("No finite moves in this window");
                    return;
                };
                let (hit, clicked) = view.paint(ui, height, trace, tip, Display { hot, time: sim.t, layers: *layers, flags });
                let unit = |x: f64| if x.abs() < 0.0005 { 0.0 } else { x };
                let (a, b) = view.axes();
                let [h, r] = plane.project(tip);
                ui.monospace(format!("{a} {:.3}   {b} {:.3} mm", unit(h), unit(r)));
                if held {
                    ui.weak("Calculating stock. Seeking is paused.");
                } else if let Some(p) = hit {
                    let [hx, hr] = plane.project(sc.at(p.time).pos);
                    ui.weak(format!("Move {} · {:.3} s · {a} {:.3}  {b} {:.3}", p.move_index + 1, p.time, unit(hx), unit(hr)));
                } else if dwell {
                    ui.weak("Dwell · tool stationary");
                } else if !layers.feeds && !layers.rapids && (!trace.has_connections || !layers.connections) {
                    ui.weak("Select a motion type to show its path.");
                } else {
                    let note = if trace.curved { "Curves sampled" } else { "Dashed rapid" };
                    ui.weak(format!("Click or drag a path to seek · {note}")).on_hover_text(
                        "Map filters leave the 3D view and checks unchanged. A crossing in projection does not show contact. Overlaps prefer the closer time. Full travel includes approaches.",
                    );
                }
                if trace.partial {
                    ui.weak("Large operation. Showing nearby moves only.");
                }
                target = destination(hit, clicked, held, sc.total);
            });
        });
    if close {
        v.open = false;
        v.cache = Default::default();
    } else if let Some(t) = target {
        jump(st, t);
        ui.ctx().request_repaint();
    }
}

struct View {
    plane: Plane,
    center: [f64; 2],
    span: [f64; 2],
}
impl View {
    fn axes(&self) -> (&'static str, &'static str) {
        match self.plane {
            Plane::Xz => ("Z", "X"),
            Plane::Yz => ("Z", "Y"),
            Plane::Xy => ("X", "Y"),
        }
    }

    fn fit(trace: &Trace, plane: Plane, full: bool) -> Option<Self> {
        let [lo, hi] = trace.extent(plane, full)?;
        let center = [lo[0].midpoint(hi[0]), lo[1].midpoint(hi[1])];
        let span = [(hi[0] - lo[0]).max(1.), (hi[1] - lo[1]).max(1.)];
        span.iter().all(|f| f.is_finite()).then_some(Self { plane, center, span })
    }

    fn paint(&self, ui: &mut Ui, height: f32, trace: &Trace, tip: Point3, display: Display) -> (Option<Pick>, bool) {
        let Display { hot: active, time: now, layers, flags } = display;
        let pal = theme::current();
        let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), height), egui::Sense::click_and_drag());
        let pen = ui.painter_at(rect);
        pen.rect_filled(rect, 4., pal.tool_ground);
        let plot = rect.shrink2(vec2(16., 21.));
        let scale = (f64::from(plot.width()) / self.span[0]).min(f64::from(plot.height()) / self.span[1]) * 0.9;
        if !(scale > 0. && scale.is_finite()) {
            return (None, false);
        }
        let screen = |p: Point3| {
            let [x, y] = self.plane.project(p);
            plot.center() + vec2(((x - self.center[0]) * scale) as f32, ((self.center[1] - y) * scale) as f32)
        };
        let (a, b) = self.axes();
        let font = FontId::monospace(11.);
        let low = self.center[0] - f64::from(plot.width()) * 0.5 / scale;
        let high = self.center[0] + f64::from(plot.width()) * 0.5 / scale;
        pen.text(rect.left_bottom() + vec2(6., -2.), Align2::LEFT_BOTTOM, format!("{a} {low:.2}"), font.clone(), pal.tool_note);
        pen.text(rect.right_bottom() - vec2(6., 2.), Align2::RIGHT_BOTTOM, format!("{a} {high:.2}"), font.clone(), pal.tool_note);
        pen.text(rect.left_top() + vec2(6., 2.), Align2::LEFT_TOP, format!("+{b} ↑"), font.clone(), pal.tool_note);
        let area = pen.with_clip_rect(plot);
        let dragging = response.dragged_by(egui::PointerButton::Primary);
        let cursor = if dragging { response.interact_pointer_pos() } else { response.hover_pos() }.filter(|p| plot.contains(*p));
        let mut candidates = Candidates::default();
        for hot in [false, true] {
            for e in &trace.lines {
                if (Some(e.index) == active) != hot {
                    continue;
                }
                let Some(e) = e.shown(layers, active, now, tip) else { continue };
                let start = screen(e.from);
                let end = screen(e.to);
                let ink = if hot {
                    pal.mount_tip
                } else if e.connection {
                    pal.tool_note
                } else if e.rapid {
                    pal.tool_shank
                } else {
                    pal.tool_flute
                };
                let width = if hot { 3. } else { 1.5 };
                if let Some([a, b]) = clip(plot, start, end) {
                    if let Some(risk) = flags.and_then(|f| f.risk(e.index)) {
                        let tint = if risk == crate::nc::flags::Risk::Contact { pal.bad_ink } else { pal.warn_ink };
                        area.line_segment([a, b], Stroke::new(width + 4., tint.gamma_multiply(0.55)));
                    }
                    let stroke = Stroke::new(width, ink);
                    if e.rapid {
                        area.extend(egui::Shape::dashed_line(&[a, b], stroke, 5., 3.));
                    } else {
                        area.line_segment([a, b], stroke);
                    }
                }
                if layers.points {
                    if e.last && plot.contains(end) {
                        area.circle_stroke(end, 2.5, Stroke::new(1., ink));
                    }
                    if e.start.is_some() && plot.contains(start) {
                        area.circle_filled(start, 2.5, ink);
                    }
                }
                if let Some(mouse) = cursor {
                    candidates.add(&e, start, end, mouse, plot, &display);
                }
            }
        }
        let p = screen(tip);
        if plot.contains(p) {
            area.circle_filled(p, 5., pal.tool_ground);
            area.circle_stroke(p, 4., Stroke::new(2., pal.mount_tip));
        } else {
            pen.text(rect.right_top() - vec2(6., -2.), Align2::RIGHT_TOP, "Point outside view", font, pal.tool_note);
        }
        let nearest = candidates.best();
        let clicked = response.clicked() || dragging;
        if let (Some(p), Some(_)) = (cursor, nearest) {
            area.circle_stroke(p, 7., Stroke::new(1.5, pal.tool_note));
            response.on_hover_cursor(egui::CursorIcon::PointingHand);
        }
        (nearest, clicked)
    }
}

/// Snap actual move endpoints separately from their drawing chords.
/// Project onto the original stroke, even if a long rapid is clipped.
/// This keeps the time origin at the commanded point outside the plot.
#[derive(Default)]
struct Candidates {
    start: Option<Pick>,
    end: Option<Pick>,
    stroke: Option<Pick>,
}

impl Candidates {
    fn add(&mut self, e: &map::Line, p: Pos2, q: Pos2, mouse: Pos2, plot: Rect, display: &Display) {
        let offer = |slot: &mut Option<Pick>, target: Pos2, time: f64| {
            let pick = Pick { move_index: e.index, time, distance: mouse.distance(target) };
            if pick.distance <= 6. && plot.contains(target) && nearer(*slot, pick, display.time) {
                *slot = Some(pick);
            }
        };
        if display.layers.points {
            if let Some(t) = e.start {
                offer(&mut self.start, p, t);
            }
            if e.last {
                // The following move can own the exact boundary.
                offer(&mut self.end, q, e.t1.next_down().max(e.t0));
            }
        }
        let d = q - p;
        let length = d.length_sq();
        if !length.is_finite() || length <= 0. {
            return;
        }
        // Center the projection before taking a dot product. The screen
        // rounds the two endpoints independently to f32. A click on the
        // displayed midpoint must still select the exact half-time.
        let middle = egui::pos2(p.x.midpoint(q.x), p.y.midpoint(q.y));
        let f = if mouse == p { 0. } else if mouse == q { 1. } else { 0.5 + (mouse - middle).dot(d) / length };
        if !(0.0..=1.0).contains(&f) || (f == 0. && e.start.is_some()) || (f == 1. && e.last) {
            return;
        }
        let at = e.t0 + (e.t1 - e.t0) * f64::from(f);
        offer(&mut self.stroke, p + d * f, at.min(e.t1.next_down()).max(e.t0));
    }

    fn best(self) -> Option<Pick> {
        match (self.start, self.end) {
            (Some(a), Some(b)) if b.distance < a.distance => Some(b),
            _ => self.start.or(self.end).or(self.stroke),
        }
    }
}

fn nearer(prior: Option<Pick>, new: Pick, now: f64) -> bool {
    prior.is_none_or(|p| {
        new.distance < p.distance || (new.distance == p.distance && (new.time - now).abs() < (p.time - now).abs())
    })
}

// Clip before tessellating dashes. A distant home position must never
// cause allocations proportional to the off-screen distance.
fn clip(rect: Rect, a: Pos2, b: Pos2) -> Option<[Pos2; 2]> {
    let d = b - a;
    if !a.is_finite() || !d.is_finite() {
        return None;
    }
    let (mut lo, mut hi) = (0f32, 1f32);
    for (u, v) in [(-d.x, a.x - rect.left()), (d.x, rect.right() - a.x), (-d.y, a.y - rect.top()), (d.y, rect.bottom() - a.y)] {
        if u < 0. {
            lo = lo.max(v / u);
        } else if u > 0. {
            hi = hi.min(v / u);
        } else if v < 0. {
            return None;
        }
        if lo > hi {
            return None;
        }
    }
    Some([rect.clamp(a + d * lo), rect.clamp(a + d * hi)])
}

#[cfg(test)]
#[path = "motion_panel/tests.rs"]
mod tests;
