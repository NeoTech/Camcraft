//! The form seam's SolidCraft adapter (#655, decisions 4601 and
//! 655-solidcraft-ui-kit, 4603): the seam's checkbox, buttons, dropdowns and
//! number fields draw with SolidCraft's kit components. Each kit control draws under a scoped
//! SolidCraft token set that is filled from CamCraft's live theme (fills,
//! border, hover, accent, ink, label size, corner), so the controls take
//! CamCraft's palette and no theme is published to the kit. Names stay
//! CamCraft's: a kit control outside a kit row reports an empty label,
//! which is cleared here so the row's `labelled_by` name holds.
//! Provenance: our own adapter over SolidCraft's public kit and theme APIs
//! (MIT OR Apache-2.0 at the pinned rev; decision 655).

use egui::{Response, Ui, Vec2, WidgetText};
use solidcraft_theme::{Tokens, scoped_panel_tokens};
use solidcraft_ui_kit::Button;

use super::form::check_row_with;
use crate::egui_app::{contrast, theme};

/// SolidCraft's tokens with CamCraft's live theme on the parts that a
/// seam control paints: the control fill and border, the hover, the
/// accent and the ink on it, the text ink, the label size and the corner.
fn kit_tokens(ui: &Ui) -> Tokens {
    let cam = theme::current();
    let mut tokens = if contrast::light_ground(cam.ink) { Tokens::light() } else { Tokens::dark() };
    let stroke = ui.visuals().widgets.inactive.bg_stroke;
    tokens.control_fill = cam.field_bg;
    tokens.control_border = stroke.color;
    tokens.borders.control = Some(stroke);
    tokens.borders.bevel = None;
    tokens.hover = cam.field_hover;
    tokens.selected_bg = cam.field_active;
    tokens.selected_ink = cam.text;
    tokens.form_primary = cam.accent_hover;
    tokens.form_primary_fill = cam.accent;
    tokens.on_accent = contrast::on_fill(cam.accent);
    tokens.form_ink = cam.text;
    tokens.font_label = cam.font_label;
    tokens.space_14 = ui.spacing().icon_width;
    tokens.radius_sm = cam.radius_widget.min((0.3 * tokens.space_14).round() as u8);
    tokens
}

/// Run `add` with the kit drawing in CamCraft's palette ([`kit_tokens`]).
pub(crate) fn kit_scope<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    let _palette = scoped_panel_tokens(kit_tokens(ui));
    add(ui)
}

pub(crate) fn solidcraft_check_row(ui: &mut Ui, label: &str, value: &mut bool) -> Response {
    check_row_with(ui, label, value, |ui, value| kit_scope(ui, |ui| solidcraft_ui_kit::checkbox(ui, "", value)))
}

/// A checkbox with its own caption.
pub(crate) fn kit_checkbox(ui: &mut Ui, value: &mut bool, label: impl Into<WidgetText>) -> Response {
    let label: WidgetText = label.into();
    kit_scope(ui, |ui| solidcraft_ui_kit::checkbox(ui, label.text(), value))
}

/// A button: normal or small, greyed out while `enabled` is false.
pub(crate) fn kit_button(ui: &mut Ui, enabled: bool, small: bool, label: impl Into<WidgetText>) -> Response {
    let kind = if small { Button::Small } else { Button::Normal };
    kit_scope(ui, |ui| ui.add_enabled_ui(enabled, |ui| solidcraft_ui_kit::button(ui, label, kind)).inner)
}

/// The kit's primary button (the accent fill), greyed out while `enabled`
/// is false.
pub(crate) fn kit_primary(ui: &mut Ui, enabled: bool, label: &str) -> Response {
    kit_scope(ui, |ui| ui.add_enabled_ui(enabled, |ui| solidcraft_ui_kit::button(ui, label, Button::Primary)).inner)
}

/// The kit's dropdown at `width` over `names`.
pub(crate) fn kit_dropdown(ui: &mut Ui, id: &str, selected: &mut usize, names: &[&str], width: f32) -> Response {
    // The kit draws its arrow from the host's icon set.
    crate::egui_app::icons::ensure_kit_icons();
    let h = ui.spacing().interact_size.y;
    let r = kit_scope(ui, |ui| {
        ui.allocate_ui(Vec2::new(width, h), |ui| solidcraft_ui_kit::dropdown(ui, id, selected, names))
            .inner
    });
    clear_empty_name(&r);
    r
}

/// The kit's number field (#4603), in its form that keeps a stored value
/// outside `range` until the user edits it (`number_field_preserving`): a
/// draw never writes a value. The kit draws its own bevel and keeps an
/// untouched value exact (SolidCraft #24233); the seam's commit policy is
/// `fields::numeric`. The kit's empty row label is cleared so the seam's
/// name holds.
pub(crate) fn kit_number_field_preserving<T: egui::emath::Numeric>(
    ui: &mut Ui,
    value: &mut T,
    range: std::ops::RangeInclusive<T>,
    speed: f64,
    suffix: &str,
) -> Response {
    let r = kit_scope(ui, |ui| solidcraft_ui_kit::number_field_preserving(ui, value, range, speed, suffix));
    clear_empty_name(&r);
    r
}

/// Start a frame for the kit (#5268): the kit's controls publish their
/// rects and handles to `solidcraft_ui_registry` each time they draw, and
/// only `clear_handles` empties that per-thread list. The shell calls this
/// once as each frame starts, as SolidCraft's own frame loop does, so the
/// list holds one frame of entries and does not grow.
pub(crate) fn kit_frame_start() {
    solidcraft_ui_registry::clear_handles();
}

/// Paint the kit's input bevel on a native field (text rows).
pub(crate) fn kit_bevel(ui: &Ui, r: &Response) {
    kit_tokens(ui).input_bevel(ui, r);
}

fn clear_empty_name(r: &Response) {
    r.ctx.accesskit_node_builder(r.id, |b| {
        if b.label().is_some_and(str::is_empty) {
            b.clear_label();
        }
    });
}

#[cfg(test)]
mod tests {
    use egui::{Key, Role};
    use crate::egui_app::test_harness::Harness;
    use egui_kittest::kittest::{NodeT, Queryable};

    use super::solidcraft_check_row;

    #[derive(Default)]
    struct Row {
        enabled: bool,
        value: bool,
        changes: usize,
    }

    #[test]
    fn solidcraft_checkbox_reports_changes_only_for_enabled_activations() {
        let mut h = Harness::builder().build_ui_state(
            |ui, row: &mut Row| {
                let response = ui
                    .add_enabled_ui(row.enabled, |ui| {
                        solidcraft_check_row(ui, "Climb milling", &mut row.value)
                    })
                    .inner;
                row.changes += usize::from(response.changed());
            },
            Row {
                enabled: true,
                ..Row::default()
            },
        );
        h.run();
        assert_eq!(h.state().changes, 0);

        h.get_by_role_and_label(Role::Label, "Climb milling")
            .click();
        h.run();
        assert!(h.state().value);
        assert_eq!(h.state().changes, 1);

        h.get_by_role_and_label(Role::CheckBox, "Climb milling")
            .click();
        h.run();
        assert!(!h.state().value);
        assert_eq!(h.state().changes, 2);

        h.get_by_role_and_label(Role::CheckBox, "Climb milling")
            .focus();
        h.run();
        h.key_press(Key::Space);
        h.run();
        assert!(h.state().value);
        assert_eq!(h.state().changes, 3);

        h.state_mut().enabled = false;
        h.run();
        let checkbox = h.get_by_role_and_label(Role::CheckBox, "Climb milling");
        assert!(checkbox.accesskit_node().is_disabled());
        checkbox.click();
        h.run();
        h.get_by_role_and_label(Role::Label, "Climb milling")
            .click();
        h.run();
        h.key_press(Key::Space);
        h.run();
        assert!(h.state().value);
        assert_eq!(h.state().changes, 3);
    }
}
