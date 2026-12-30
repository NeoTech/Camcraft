//! Select a move start on a projection of the actual playback tape.
//! Provenance: our simulation cursor, theme and embedded operation viewer.
//! The projection does not move the stock or draw a contact envelope.

use crate::egui_app::{
    layout::{Look, Seg, kit_checkbox, kit_segments},
    shell, theme,
};
use crate::play_inspect::map::{self, Plane, Trace};
use crate::state::State;
use camcraft_app::geometry::Point3;
use egui::{Align2, FontId, Pos2, Rect, Stroke, Ui, vec2};

#[derive(Clone, Copy)]
struct Pick {
    move_index: usize,
    time: f64,
    distance: f32,
}

struct Display {
    hot: Option<usize>,
    time: f64,
    points: bool,
    rapids: bool,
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
    let held = crate::play_precalc::holds_playhead(st);
    let mut close = false;
    let mut target = None;
    let v = &mut st.inspect.map;
    let width = (pane.width() * 0.50).min(pane.width() - 32.).clamp(220., 440.);
    let height = (pane.height() * 0.45).min(pane.height() - 190.).clamp(94., 350.);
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
                let plane = v.plane.unwrap_or(if nc { Plane::Xz } else { trace.auto });
                let mut points = !v.hide_points;
                let mut rapids = !v.hide_rapids;
                ui.horizontal_wrapped(|ui| {
                    kit_checkbox(ui, &mut points, "Move starts").on_hover_text(
                        "Select a start to pause on that move. Overlapping points prefer the nearest move in time.",
                    );
                    kit_checkbox(ui, &mut rapids, "Rapids").on_hover_text("Show rapid travel as dashed lines.");
                    let scope = if trace.partial { "Window" } else { "Op" };
                    ui.weak(format!("{scope} {} · move {}", trace.op + 1, i + 1));
                });
                v.hide_points = !points;
                v.hide_rapids = !rapids;
                let frame = sc.at(sim.t);
                let tip = frame.pos;
                let dwell = matches!(frame.readout, camcraft_app::sim::Readout::Dwell(_));
                let hot = (!dwell).then_some(i);
                let Some(view) = View::fit(trace, plane, v.full) else {
                    ui.weak("No finite moves in this window");
                    return;
                };
                let (hit, clicked) = view.paint(ui, height, trace, tip, Display { hot, time: sim.t, points, rapids });
                let unit = |x: f64| if x.abs() < 0.0005 { 0.0 } else { x };
                let (a, b) = view.axes();
                let [h, r] = plane.project(tip);
                ui.monospace(format!("{a} {:.3}   {b} {:.3} mm", unit(h), unit(r)));
                if held {
                    ui.weak("Calculating stock. Seeking is paused.");
                } else if dwell {
                    ui.weak("Dwell · tool stationary");
                } else if let Some(p) = hit {
                    ui.label(format!("Move {} · {:.3} s", p.move_index + 1, p.time));
                } else {
                    let cut = if trace.curved { "Feed · sampled curves" } else { "Feed" };
                    ui.weak(format!("{cut}   /   Dashed rapid   /   Active move")).on_hover_text(
                        "Projected tool positions. A 2D crossing does not imply contact. Full travel shows clipped rapid moves.",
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
        let mut lo = [f64::INFINITY; 2];
        let mut hi = [f64::NEG_INFINITY; 2];
        let mut any = false;
        for e in &trace.lines {
            if !full && e.rapid {
                continue;
            }
            any = true;
            for v in [e.from, e.to] {
                let q = plane.project(v);
                for j in 0..2 {
                    lo[j] = lo[j].min(q[j]);
                    hi[j] = hi[j].max(q[j]);
                }
            }
        }
        if !any {
            return if full { None } else { Self::fit(trace, plane, true) };
        }
        let center = [lo[0].midpoint(hi[0]), lo[1].midpoint(hi[1])];
        let span = [(hi[0] - lo[0]).max(1.), (hi[1] - lo[1]).max(1.)];
        span.iter().all(|f| f.is_finite()).then_some(Self { plane, center, span })
    }

    fn paint(&self, ui: &mut Ui, height: f32, trace: &Trace, tip: Point3, display: Display) -> (Option<Pick>, bool) {
        let Display { hot: active, time: _, points, rapids } = display;
        let pal = theme::current();
        let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), height), egui::Sense::click());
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
        let cursor = response.hover_pos().filter(|p| plot.contains(*p));
        let mut nearest = None;
        for hot in [false, true] {
            for e in &trace.lines {
                if (Some(e.index) == active) != hot || (e.rapid && !rapids) {
                    continue;
                }
                let start = screen(e.from);
                let end = screen(e.to);
                let ink = if hot {
                    pal.mount_tip
                } else if e.rapid {
                    pal.tool_shank
                } else {
                    pal.tool_flute
                };
                let width = if hot { 3. } else { 1.5 };
                if let Some([a, b]) = clip(plot, start, end) {
                    let stroke = Stroke::new(width, ink);
                    if e.rapid {
                        area.extend(egui::Shape::dashed_line(&[a, b], stroke, 5., 3.));
                    } else {
                        area.line_segment([a, b], stroke);
                    }
                }
                if points
                    && let Some(time) = e.start
                    && plot.contains(start)
                {
                    area.circle_filled(start, 2.5, ink);
                    if let Some(mouse) = cursor {
                        let pick = Pick { move_index: e.index, time, distance: mouse.distance(start) };
                        if pick.distance <= 7. && nearer(nearest, pick, display.time) {
                            nearest = Some(pick);
                        }
                    }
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
        let clicked = response.clicked();
        if let (Some(p), Some(_)) = (cursor, nearest) {
            area.circle_stroke(p, 7., Stroke::new(1.5, pal.tool_note));
            response.on_hover_cursor(egui::CursorIcon::PointingHand);
        }
        (nearest, clicked)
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
mod tests {
    use super::*;
    use egui::pos2;

    #[test]
    fn picking_the_middle_dot_reports_its_real_start_and_a_hidden_dot_does_nothing() {
        use camcraft_app::{
            cl::{Move, MoveKind, Toolpath},
            sim::{Traverse, script},
        };
        use std::sync::Arc;
        let mut path = Toolpath::default();
        for n in 0..2 {
            let z = n as f64;
            path.moves.push(Move::new(MoveKind::Feed, Point3::new(3., 0., z), Point3::new(3., 0., z + 1.), Some(60.)));
        }
        let sc = Arc::new(script([("Bore", &path)], &Traverse::default()));
        let mut cache = map::Cache::default();
        let trace = cache.get(&sc, 0).unwrap();
        let view = View::fit(trace, Plane::Xz, true).unwrap();
        let paint = move |ui: &mut Ui, result: &mut (bool, Pos2, Option<f64>)| {
            let r = ui.available_rect_before_wrap();
            result.1 = pos2(r.center().x, r.top() + 80.);
            let (pick, clicked) = view.paint(
                ui,
                160.,
                trace,
                Point3::new(3., 0., 0.),
                Display { hot: Some(0), time: 0., points: result.0, rapids: true },
            );
            if clicked {
                result.2 = destination(pick, clicked, false, sc.total);
            }
        };
        let mut h = egui_kittest::Harness::builder().with_size(vec2(320., 250.)).build_ui_state(paint, (true, Pos2::ZERO, None));
        h.run_steps(3);
        for points in [true, false] {
            h.state_mut().0 = points;
            h.state_mut().2 = None;
            let pos = h.state().1;
            h.hover_at(pos);
            h.run_steps(2);
            for pressed in [true, false] {
                h.event(egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: egui::Modifiers::NONE,
                });
                h.run_steps(2);
            }
            assert_eq!(h.state().2, points.then_some(1.));
        }
    }

    #[test]
    fn a_move_pick_requires_a_live_cursor_and_a_finite_time_on_the_tape() {
        let p = Pick { move_index: 1, time: 3., distance: 1. };
        assert_eq!(destination(Some(p), true, false, 3.), Some(3.));
        assert_eq!(destination(Some(p), true, true, 5.), None);
        assert_eq!(destination(Some(p), false, false, 5.), None);
        assert_eq!(destination(None, true, false, 5.), None);
        for time in [-1., f64::NAN, f64::INFINITY, 3.0001] {
            assert_eq!(destination(Some(Pick { time, ..p }), true, false, 3.), None);
        }
        let near = Pick { move_index: 9, time: 27., ..p };
        assert!(nearer(Some(p), near, 26.));
        assert!(!nearer(Some(near), p, 26.));
        let after_dwell = Pick { move_index: 11, time: 300., ..p };
        assert!(nearer(Some(after_dwell), p, 12.));
        assert!(!nearer(Some(p), after_dwell, 12.));
    }

    #[test]
    fn clip_before_tessellating_rapids_even_for_a_distant_home() {
        let rect = Rect::from_min_max(pos2(0., 0.), pos2(30., 20.));
        assert_eq!(clip(rect, pos2(-1000000., 10.), pos2(20., 10.)), Some([pos2(0., 10.), pos2(20., 10.)]));
        assert_eq!(clip(rect, pos2(-5., 22.), pos2(40., 22.)), None);
        assert_eq!(clip(rect, pos2(f32::NAN, 10.), pos2(10., 3.)), None);
    }
}
