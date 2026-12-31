//! An axial section through playback stock, in the workpiece frame.
//! Provenance: original view of CamCraft's signed field and machine geometry.
//! Jaw markers are axial references. A section does not test interference.

use super::SECTION;
use crate::egui_app::{
    layout::{Look, Seg, kit_segments},
    shell, theme,
};
use crate::state::State;
use crate::turn_section::{Meridian, Section};
use crate::turn_setup::TurnSetup;
use egui::{Align2, FontId, Rect, Stroke, Ui, pos2, vec2};

pub(super) fn draw(ui: &Ui, state: &mut State, pane: Rect) {
    let Some(sim) = state.sim else { return };
    let same_document = matches!(state.field_mode, Some((true, _, rev)) if rev == state.doc_version);
    let failure = same_document && matches!(state.field_view, Some(Err(_)));
    let current = same_document && !state.layer_play.on && state.inspect.clock.current(sim.t);
    // The eye consumes a publication after egui draws the panel. Give
    // paused seeks one more frame even if that take drains the worker.
    if !failure && !current && (state.field_play.is_some() || !same_document) {
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(50));
    }
    let mut plane = state.inspect.plane.unwrap_or(if state.nc.play.is_some() { Meridian::X } else { Meridian::Y });
    let mut close = false;
    let width = (pane.width() - 48.).clamp(200., 314.);
    let height = (pane.height() * 0.31).clamp(76., 182.);
    egui::Area::new(egui::Id::unique("playback-stock-section"))
        .order(egui::Order::Foreground)
        .default_pos(pane.min + vec2(12., 12.))
        .constrain_to(pane)
        .movable(true)
        .show(ui.ctx(), |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                ui.set_width(width);
                ui.horizontal(|ui| {
                    ui.strong(SECTION).on_hover_text("A sample of remaining material in world millimetres, before any display rotation. Drag to move.");
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        close = ui.button("Close section").clicked();
                    });
                });
                if close { return; }
                ui.horizontal(|ui| {
                    let opts = [Seg::new(Meridian::X, "XZ"), Seg::new(Meridian::Y, "YZ")];
                    kit_segments(ui, "Section plane", &mut plane, &opts, Look::Inline);
                    if current || failure {
                        ui.weak("World · mm");
                    } else {
                        ui.weak("Updating stock…");
                    }
                });
                if !failure && (!same_document || (!current && crate::play_setup::playing(state).is_some())) {
                    ui.label("Waiting for setup stock…");
                    return;
                }
                let fit = state.inspect.fit.get(&state.world);
                if let Some(f) = fit {
                    ui.label(format!("{} jaws · Ø{:.2} · {:.2} past jaws", f.jaws, f.stock_od, f.projection))
                        .on_hover_text(format!("Original stock Z {:.3} to {:.3} mm. Chuck face Z {:.3}, jaw front Z {:.3}. These are setup dimensions only.",
                            f.stock_bottom_z, f.stock_front_z, f.chuck_face_z, f.jaw_front_z));
                }
                if state.layer_play.on {
                    ui.label("Preparing CPU stock…");
                    return;
                }
                let field = match &state.field_view {
                    Some(Ok(field)) => field,
                    Some(Err(why)) => {
                        ui.label("Stock unavailable").on_hover_text(why);
                        return;
                    }
                    None => {
                        ui.label("Waiting for the first cut field…");
                        return;
                    }
                };
                let center = fit.map(|f| f.center_xy);
                let Some(section) = state.inspect.slice.get(field, center, plane) else {
                    ui.label("This field cannot be sectioned.");
                    return;
                };
                let center = section.axis_xy;
                let target = field.target.as_ref().map(|part| state.inspect.outline.get(part, center, plane));
                // sc.at is in the same unturned frame as the stock field.
                // Never project an off-plane cut onto the opposite wall.
                let tip = if !state.inspect.hide_point && current {
                    let sc = shell::cached_script(state);
                    let f = sc.at(sim.t);
                    f.op.map(|_| [f.pos.x - center[0], f.pos.y - center[1], f.pos.z])
                } else { None };
                let point = tip.and_then(|t| on_plane(plane, t));
                let edges = target.as_ref().and_then(|o| o.as_deref());
                plot(ui, &section, fit, point, height, edges.unwrap_or_default());
                match target {
                    Some(Some(lines)) if lines.is_empty() => { ui.weak("No model edges in this plane"); }
                    Some(Some(_)) => { ui.label("Model outline · remaining stock in fill"); }
                    Some(None) => { ui.weak("Model outline unavailable in this plane"); }
                    None => {}
                }
                let name = if fit.is_some() { "Bar axis" } else { "Stock center" };
                let note = if tip.is_some() && point.is_none() { " · point off plane" } else { "" };
                ui.label(format!("{name} X{:.2} Y{:.2}{note}", center[0], center[1]));
                ui.weak(format!("Cell {:.3} · sample {:.3} mm", section.cell_mm, section.pitch_mm))
                    .on_hover_text("CPU field at the latest stock update. Display sampling can omit fine features. Use the simulation checks for clearance.");
            });
        });
    state.inspect.plane = Some(plane);
    if close {
        state.inspect.section = false;
        state.inspect.slice = Default::default();
        state.inspect.outline = Default::default();
        state.inspect.fit = Default::default();
    }
}

fn on_plane(plane: Meridian, relative: [f64; 3]) -> Option<[f64; 2]> {
    let [x, y, z] = relative;
    let (r, d) = match plane {
        Meridian::X => (x, y),
        Meridian::Y => (y, x),
    };
    (d.abs() < 1e-6 && z.is_finite() && r.is_finite()).then_some([z, r])
}

fn plot(
    ui: &mut Ui,
    s: &Section,
    fit: Option<TurnSetup>,
    point: Option<[f64; 2]>,
    height: f32,
    edges: &[crate::turn_section::outline::Edge],
) {
    let pal = theme::current();
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), height), egui::Sense::hover());
    let pen = ui.painter_at(rect);
    pen.rect_filled(rect, 4., ui.visuals().extreme_bg_color);
    let z0 = fit.map_or(s.z[0], |f| f.chuck_face_z.min(s.z[0]));
    let z1 = s.z[1];
    let scale = (f64::from(rect.width() - 22.) / (z1 - z0)).min(f64::from(rect.height() - 38.) / (s.radial[1] - s.radial[0]));
    if !scale.is_finite() || scale <= 0. {
        return;
    }
    let mid = z0.midpoint(z1);
    let p = |z: f64, r: f64| rect.center() + vec2(((z - mid) * scale) as f32, (-r * scale) as f32);
    let stock_ink = pal.accent;
    for a in &s.spans {
        let span = Rect::from_two_pos(p(a.z[0], a.radial[0]), p(a.z[1], a.radial[1]));
        pen.rect_filled(span, 0., stock_ink);
    }
    let x0 = p(z0, 0.).x;
    let x1 = p(z1, 0.).x;
    let mut x = rect.left() + 4.;
    while x < rect.right() - 4. {
        pen.line_segment([pos2(x, rect.center().y), pos2(x + 5., rect.center().y)], Stroke::new(1., pal.text));
        x += 9.;
    }
    let font = FontId::monospace(11.);
    pen.text(pos2(rect.left() + 6., rect.bottom() - 2.), Align2::LEFT_BOTTOM, format!("Z{z0:.2}"), font.clone(), pal.text_dim);
    pen.text(pos2(rect.right() - 6., rect.bottom() - 2.), Align2::RIGHT_BOTTOM, format!("Z{z1:.2}"), font.clone(), pal.text_dim);
    if let Some(f) = fit {
        let jaw = p(f.jaw_front_z, 0.).x;
        let h = rect.top() + 16.;
        pen.line_segment([pos2(jaw, h), pos2(jaw, rect.bottom() - 16.)], Stroke::new(1.5, pal.warn_ink));
        pen.text(
            pos2(rect.left() + 6., rect.top() + 1.),
            Align2::LEFT_TOP,
            format!("Jaw Z{:.2}", f.jaw_front_z),
            font,
            pal.warn_ink,
        );
    }
    let window = Rect::from_two_pos(p(s.z[0], s.radial[0]), p(s.z[1], s.radial[1])).expand(1.);
    let detail = pen.with_clip_rect(rect.intersect(window));
    for &[[az, ar], [bz, br]] in edges {
        detail.line_segment([p(az, ar), p(bz, br)], Stroke::new(1.5, pal.text));
    }
    if let Some([z, r]) = point {
        let c = p(z, r);
        if rect.shrink(4.).contains(c) {
            pen.circle_filled(c, 4., pal.text);
            pen.circle_filled(c, 2., ui.visuals().extreme_bg_color);
        }
    }
    if let Some(at) = resp.hover_pos().filter(|a| a.x >= x0 && a.x <= x1) {
        let z = mid + f64::from(at.x - rect.center().x) / scale;
        let r = f64::from(rect.center().y - at.y) / scale;
        resp.on_hover_text(format!("World Z {z:.2} mm\nSigned radius {r:.2} mm"));
    }
}

#[test]
fn never_projects_an_off_plane_or_non_finite_tip() {
    assert_eq!(on_plane(Meridian::X, [-2., 0., 8.]), Some([8., -2.]));
    assert_eq!(on_plane(Meridian::Y, [0., 4., -1.]), Some([-1., 4.]));
    assert_eq!(on_plane(Meridian::X, [0., 1., -1.]), None);
    assert_eq!(on_plane(Meridian::Y, [0., f64::NAN, -1.]), None);
}
