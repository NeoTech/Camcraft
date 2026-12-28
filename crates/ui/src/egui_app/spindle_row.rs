//! The spindle speed of an operation: one row on every page. It shows the speed that the
//! program commands (`posting::posted_rpm_in`): the operation's own, else that of its tool for
//! the material of the stock. A number that is typed there is this operation's own and never
//! writes the tool, which other operations use too; "Back to automatic" in the menu of the
//! field takes it away again. The field shows rpm, or the cutting (surface) speed through the
//! diameter: m/min in a millimetre document, SFM in an inch one; the other one stands dim
//! beside it. What the number does to the feeds is the law of the page (`op_draft_tool`).
//!
//! Two kinds have no field: a turning operation at constant surface speed (G96) until it is
//! switched to a fixed speed, and a tapping cycle, whose feed is its pitch at the speed of the
//! tool.
//!
//! Provenance: the handbook relation Vc = pi D n (machine-tool handbooks;
//! `camcraft_tools::cutting` uses the same).

use egui::Ui;

use camcraft_app::operation::Family;
use camcraft_app::operation::origins::typed_rpm;
use camcraft_app::schema::Operation;
use camcraft_app::tools::Tool;
use camcraft_app::units::{self, Unit};
use camcraft_app::{cutting, cutting_rows, cutting_turn, machine, posting, setup_workholding, stock_material, tool_cutting};

use super::fields::numeric;
use super::layout::{self, button, consequence_wide, list_row_wrapped, prop_row, prop_row_hint};
use crate::state::{State, UiTarget};

/// The label of the row.
pub(crate) const SPINDLE: &str = "Spindle speed";
/// The items of the field's menu.
pub(crate) const BACK: &str = "Back to automatic";
pub(crate) const SHOW_VC: &str = "Show surface speed (Vc)";
pub(crate) const SHOW_RPM: &str = "Show rpm";
/// The button that ends the constant surface speed of a turning operation.
pub(crate) const FIXED: &str = "Use fixed rpm";
/// The link to the tool, for a tap.
pub(crate) const TOOL: &str = "Tool";

/// The cutting speed of `rpm` on a cutter of diameter `d_mm`: m/min in a
/// millimetre document, SFM (surface feet per minute) in an inch one.
pub(super) fn surface_speed(rpm: f64, d_mm: f64, u: Unit) -> f64 {
    let m_per_min = camcraft_app::tool_cutting_inverse::surface_speed(d_mm, rpm);
    units::cutting_speed_to_display(m_per_min, u)
}

/// The rpm that gives cutting speed `vc` ([`surface_speed`]'s unit) on a
/// cutter of diameter `d_mm`; `None` for a diameter or speed that names no
/// spindle speed (zero, negative, non-finite).
pub(super) fn rpm_for(vc: f64, d_mm: f64, u: Unit) -> Option<f64> {
    if !(vc.is_finite() && vc > 0.0 && d_mm.is_finite() && d_mm > 0.0) {
        return None;
    }
    let m_per_min = units::cutting_speed_from_display(vc, u);
    let rpm = tool_cutting::rpm_for(m_per_min, d_mm);
    rpm.is_finite().then_some(rpm)
}

/// [`rpm_for`] in whole rpm, rounded down: a program states a whole speed, and a typed
/// surface speed is not passed.
fn whole_rpm_for(vc: f64, d_mm: f64, u: Unit) -> Option<f64> {
    rpm_for(vc, d_mm, u).map(|rpm| if rpm >= 1.0 { (rpm + 1e-6).floor() } else { rpm })
}

/// Why a committed value `v` set no speed, for the status line, or
/// `None` when it did (or was simply the tool's speed already). In
/// surface mode a zero / non-finite diameter is the cause, not the speed.
pub(super) fn refusal(rpm: Option<f64>, as_vc: bool, d_mm: f64) -> Option<&'static str> {
    if as_vc && !(d_mm.is_finite() && d_mm > 0.0) {
        return Some("spindle speed not changed: tool diameter must be above zero to show or set surface speed");
    }
    match rpm {
        Some(r) if r.is_finite() && r > 0.0 => None,
        _ => Some("spindle speed not changed: it must be above zero"),
    }
}

/// `rpm` held to the machine's stated `spindle_max`, with the note to show
/// when it was held (the same hold `cutting::compute` applies to a
/// suggestion; the machine check refuses an over-limit speed regardless).
pub(super) fn hold_to_machine(rpm: f64, spindle_max: Option<f64>) -> (f64, Option<String>) {
    match spindle_max {
        Some(hi) if hi.is_finite() && hi > 0.0 && rpm > hi => {
            (hi.floor(), Some(format!("spindle speed {rpm:.0} rpm held to the machine's maximum {hi:.0}")))
        }
        _ => (rpm, None),
    }
}

/// The diameter that the surface speed is read at: a lathe turns the work, so it is the swing
/// of the stock and not the size of the insert. `None`: not known.
fn speed_diameter(state: &State, op: &Operation, tool: &Tool) -> Option<f64> {
    let d = if op.params.kind().info().family() == Family::Turn { state.frame_cache.turning_diameter.read(&state.world, op.setup.as_deref()) } else { Some(tool.diameter) };
    d.filter(|d| d.is_finite() && *d > 0.0)
}

fn vc_unit(u: Unit) -> &'static str {
    match u {
        Unit::Millimeters => "m/min",
        Unit::Inches => "SFM",
    }
}

/// The row of the operation `op`, as the page shows it, with its tool.
pub(super) fn row(ui: &mut Ui, state: &mut State, op: &Operation, tool: &Tool) {
    if !posting::spins_spindle(tool.kind) {
        return;
    }
    if posting::feed_depends_on_spindle(&op.params, Some(tool.kind)) {
        tap_row(ui, state, op, tool);
    } else if !surface_row(ui, state, op, tool) {
        field_row(ui, state, op, tool);
    }
    // The limits of the machine, the tool and the chuck are facts of the job: in view.
    for note in cutting::spindle_override_notes(&state.world, op, tool) {
        consequence_wide(ui, &note);
    }
}

/// "S 5889": the speed that the program commands for `op`, for the header of the
/// Tool group; "G96 S185" for a constant surface speed. `None`: nothing turns.
pub(super) fn summary(state: &State, op: &Operation, tool: &Tool) -> Option<String> {
    if !posting::spins_spindle(tool.kind) {
        return None;
    }
    let setup = op.setup.as_deref();
    if posting::feed_depends_on_spindle(&op.params, Some(tool.kind)) {
        return Some(format!("S {:.0}", cutting_rows::rpm_in(&state.world, setup, tool)));
    }
    let css = setup_workholding::css_of(&state.world, setup, cutting_turn::css_of(&op.params, tool));
    Some(match css.filter(|_| op.spindle_rpm.is_none()) {
        Some(css) => format!("G96 S{:.0}", units::cutting_speed_to_display(css.vc, state.units())),
        None => format!("S {:.0}", posting::posted_rpm_in(&state.world, op, tool)),
    })
}

/// A tap feeds at its pitch times the speed of the tool, which is set on the tool.
fn tap_row(ui: &mut Ui, state: &mut State, op: &Operation, tool: &Tool) {
    let rpm = cutting_rows::rpm_in(&state.world, op.setup.as_deref(), tool);
    if layout::value_link(ui, SPINDLE, &format!("{rpm:.0} rpm"), TOOL) {
        crate::actions::target(state, UiTarget::Tool(op.tool.clone()));
    }
    let u = state.units();
    layout::result(ui, &format!("Vc {:.0}, set on the tool", surface_speed(rpm, tool.diameter, u)));
    if op.spindle_rpm.is_some() && layout::value_link(ui, "", "A tap takes no speed of the operation", BACK) {
        state.put_speed_in_draft(None);
    }
}

/// The constant surface speed of a turning operation, as the lathe post writes it (G96, with
/// the lowest of the ceilings of the tool, the chuck and the machine). Only the button chooses
/// a fixed speed, at the swing of the work. False: the operation runs a fixed speed.
fn surface_row(ui: &mut Ui, state: &mut State, op: &Operation, tool: &Tool) -> bool {
    let setup = op.setup.as_deref();
    let css = setup_workholding::css_of(&state.world, setup, cutting_turn::css_of(&op.params, tool));
    let Some(css) = css.filter(|_| op.spindle_rpm.is_none()) else { return false };
    let most = machine::of_setup(&state.world, setup).1.and_then(|m| m.spindle_max);
    let cap = [css.max_rpm, most].into_iter().flatten().filter(|r| r.is_finite() && *r > 0.0).reduce(f64::min);
    let u = state.units();
    let limit = cap.map_or_else(|| "no rpm limit".to_owned(), |r| format!("max {r:.0} rpm"));
    let words = format!("G96 S{:.0} {} \u{b7} {limit}", units::cutting_speed_to_display(css.vc, u), vc_unit(u));
    prop_row_hint(ui, SPINDLE, "the surface speed that the tool states: the spindle turns faster at a smaller diameter", |ui| list_row_wrapped(ui, words));
    let clicked = prop_row(ui, "", |ui| button(ui, FIXED).on_hover_text("switch to G97, one speed at each diameter, for this operation only").clicked());
    if clicked {
        // Without a stock the speed that the tool states is the one to start from.
        let at = speed_diameter(state, op, tool).and_then(|d| rpm_for(css.vc, d, Unit::Millimeters));
        let rpm = at.unwrap_or_else(|| cutting_rows::rpm_in(&state.world, setup, tool));
        let (rpm, _) = hold_to_machine(rpm.floor(), cap);
        if let Some(why) = refusal(Some(rpm), false, 0.0) {
            *state.status = why.to_owned();
        } else {
            state.put_speed_in_draft(Some(rpm));
            state.spindle_as_vc = false;
        }
    }
    true
}

fn field_row(ui: &mut Ui, state: &mut State, op: &Operation, tool: &Tool) {
    let u = state.units();
    let setup = op.setup.as_deref();
    let diameter = speed_diameter(state, op, tool);
    let as_vc = state.spindle_as_vc && diameter.is_some();
    let d = diameter.unwrap_or_default();
    let typed = typed_rpm(op).is_some();
    let rpm = posting::posted_rpm_in(&state.world, op, tool);
    let most = machine::of_setup(&state.world, setup).1.and_then(|m| m.spindle_max);
    let source = if typed {
        "typed for this operation".to_owned()
    } else if op.spindle_rpm.is_some() {
        "the suggestion".to_owned()
    } else {
        format!("from {}", cutting_rows::speed_source(tool, stock_material::in_force(&state.world, setup)))
    };
    let limit = most.map_or_else(String::new, |hi| format!("; the machine's maximum is {hi:.0} rpm"));
    let help = format!("{rpm:.0} rpm, {source}{limit}. A number that you type is for this operation only: the tool keeps its own.");

    let mut v = if as_vc { surface_speed(rpm, d, u) } else { rpm };
    let suffix = if as_vc { format!(" {}", vc_unit(u)) } else { " rpm".to_owned() };
    let (given, field) = numeric::typed_while(ui, |ui| {
        prop_row_hint(ui, SPINDLE, &help, |ui| {
            let size = egui::vec2(layout::field_width(ui, layout::CTRL_W), ui.spacing().interact_size.y);
            let field = numeric::Field { suffix: &suffix, max_decimals: Some(usize::from(as_vc)), size: Some(size), ..numeric::Field::new(10.0) };
            let r = numeric::add(ui, &mut v, 0.0..=200_000.0, field);
            layout::name_by_row(ui, r)
        })
    });
    if typed {
        layout::typed_dot(ui, field.rect, "typed for this operation: Back to automatic is in the menu of the field (right click)");
    }
    let other = if as_vc { Some(format!("S {rpm:.0}")) } else { diameter.map(|d| format!("Vc {:.0}", surface_speed(rpm, d, u))) };
    if let Some(words) = other {
        layout::beside(ui, &field, &format!("{v:.0}{suffix}"), &words, &source);
    }
    let unit = if as_vc { SHOW_RPM } else { SHOW_VC };
    let items = [solidcraft_ui_kit::Item::action(BACK, BACK, "").on_if(typed), solidcraft_ui_kit::Item::action(unit, unit, "").on_if(diameter.is_some())];
    let picked = solidcraft_ui_kit::Menu::context_items(&field, &items).map(|i| i.id);
    match picked.as_deref() {
        Some(BACK) => state.put_speed_in_draft(None),
        Some(_) => state.spindle_as_vc = !as_vc,
        None if given || field.changed() => typed_speed(state, v, as_vc.then_some(d), u, most),
        None => {}
    }
}

/// The user gave the speed `v`: rpm, or the surface speed on the diameter `on`.
fn typed_speed(state: &mut State, v: f64, on: Option<f64>, u: Unit, most: Option<f64>) {
    let rpm = match on {
        Some(d) => whole_rpm_for(v, d, u),
        None => Some(v),
    };
    if let Some(why) = refusal(rpm, on.is_some(), on.unwrap_or_default()) {
        *state.status = why.to_owned();
        return;
    }
    let Some(rpm) = rpm else { return };
    let (rpm, held) = hold_to_machine(rpm, most);
    state.put_speed_in_draft(Some(rpm));
    state.op_page.speed_held = held.clone().map(|note| (rpm, note));
    if let Some(note) = held {
        *state.status = note;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn surface_speed_and_rpm_invert_in_both_units() {
        // 10 mm cutter at 3183.1 rpm is 100 m/min (pi * 10 * 3183.1 / 1000).
        let vc = surface_speed(3183.0988618379, 10.0, Unit::Millimeters);
        assert!((vc - 100.0).abs() < 1e-6, "{vc}");
        // 1/2" (12.7 mm) at 1000 rpm: pi * 0.5 * 1000 / 12 = 130.9 SFM.
        let sfm = surface_speed(1000.0, 12.7, Unit::Inches);
        assert!((sfm - 130.899_693_899_6).abs() < 1e-6, "{sfm}");
        for u in [Unit::Millimeters, Unit::Inches] {
            let r = rpm_for(surface_speed(2500.0, 6.0, u), 6.0, u).expect("a speed");
            assert!((r - 2500.0).abs() < 1e-6, "{u:?}: {r}");
        }
        assert!(rpm_for(100.0, 0.0, Unit::Millimeters).is_none(), "no diameter, no rpm");
        assert!(rpm_for(-1.0, 6.0, Unit::Millimeters).is_none(), "a negative speed is none");
    }

    #[test]
    fn a_zero_diameter_is_named_as_the_cause_in_surface_mode() {
        let why = refusal(rpm_for(100.0, 0.0, Unit::Millimeters), true, 0.0).expect("refused");
        assert!(why.contains("tool diameter"), "{why}");
        let why = refusal(Some(0.0), false, 0.0).expect("refused");
        assert!(why.contains("must be above zero") && !why.contains("diameter"), "{why}");
        assert!(refusal(Some(3000.0), true, 6.0).is_none());
    }

    #[test]
    fn a_speed_over_the_machine_maximum_is_held_to_it() {
        let (r, note) = hold_to_machine(12_000.0, Some(10_000.0));
        assert_eq!(r, 10_000.0);
        assert!(note.is_some_and(|n| n.contains("10000")));
        assert_eq!(hold_to_machine(8_000.0, Some(10_000.0)), (8_000.0, None));
        assert_eq!(hold_to_machine(12_000.0, None), (12_000.0, None));
    }
}
