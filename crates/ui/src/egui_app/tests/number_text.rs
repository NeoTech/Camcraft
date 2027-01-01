//! What a length reads in its field: three decimals, more where the number has more, and never
//! zero for a number that is not zero. The text is read from the drawn field, after typing.
//! Gate map: covers ui::egui_app::fields::numeric, ui::egui_app::fields.
//! Provenance: our own tests over the shipping number field; no vendor material.

use egui::accesskit::Role;
use egui_kittest::kittest::NodeT;

use camcraft_app::units::{self, Unit};

use super::*;
use crate::egui_app::fields::{self, numeric};
use crate::egui_app::layout;

#[test]
fn a_length_has_three_decimals_and_as_many_as_it_was_typed_with() {
    for (n, text) in [
        (25.0, "25.000"),
        (-5.0, "-5.000"),
        (0.0, "0.000"),
        (-0.0, "0.000"),
        (0.0125, "0.0125"),
        (1.234567, "1.234567"),
        (0.1234567, "0.1234567"),
        (12.3456789, "12.3456789"),
        (-123456.123456789, "-123456.123456789"),
        (0.0000001, "0.0000001"),
        (-0.0000001, "-0.0000001"),
        (0.000000025, "0.000000025"),
        (1e-12, "1e-12"),
        (-2.5e-11, "-2.5e-11"),
        // A fraction has no last digit, and a sum has the noise of one.
        (1.0 / 3.0, "0.333"),
        (53.71999999999998, "53.720"),
        (0.1 + 0.2, "0.300"),
        (1e-5 / 3.0, "3.33e-6"),
    ] {
        assert_eq!(numeric::at_least(n, 3), text);
    }
    for (n, text) in [(0.5, "0.5000"), (0.12345, "0.1235"), (0.0, "0.0000"), (1e-5, "1e-5"), (-1e-5, "-1e-5")] {
        assert_eq!(numeric::fixed(n, 4), text, "an inch field keeps its four decimals");
    }
}

/// A text with a digit that is not zero gives its number back to the field.
#[test]
fn what_a_field_reads_is_a_number_that_it_takes() {
    for n in [1e-12, -2.5e-11, 1e-5 / 3.0, 0.1234567, 1.7e-9] {
        let back = solidcraft_ui_kit::parse_number(&numeric::at_least(n, 3)).expect("a number");
        assert!((back - n).abs() <= n.abs() * 0.01, "{n} read {back}");
    }
}

/// A length field of a card in `unit`, with its stored number.
fn field(unit: Unit, stored: f64) -> Harness<'static, f64> {
    let mut h = Harness::builder().with_size(Vec2::new(420.0, 100.0)).build_ui_state(
        move |ui, v: &mut f64| {
            layout::card(ui, |ui| layout::prop_row(ui, "Offset", |ui| fields::num(ui, unit, v)));
        },
        stored,
    );
    h.run_steps(3);
    h
}

fn reads(h: &Harness<'static, f64>) -> String {
    h.get_by_role(Role::SpinButton).accesskit_node().value().unwrap_or_default()
}

#[test]
fn a_typed_number_reads_as_it_was_typed_after_the_field_is_left() {
    for text in ["0.1234567", "12.3456789", "0.0000001", "-0.0000001"] {
        let mut h = field(Unit::Millimeters, 25.0);
        h.get_by_role(Role::SpinButton).click();
        h.run();
        h.get_by_role(Role::SpinButton).type_text(text);
        h.run_steps(2);
        h.key_press(Key::Enter);
        h.run_steps(3);
        assert_eq!(*h.state(), text.parse::<f64>().expect("a number"), "stored");
        assert!(reads(&h).starts_with(text), "typed {text}, reads {:?}", reads(&h));
    }
}

/// A length too small for the four decimals of an inch field does not read as zero there, and a
/// look at it changes nothing.
#[test]
fn a_small_length_does_not_read_as_zero_in_inches() {
    for (stored, zero) in [(0.0001, false), (-0.0001, false), (0.0, true)] {
        let mut h = field(Unit::Inches, stored);
        let shown = units::to_display(stored, Unit::Inches);
        let read = reads(&h);
        assert_eq!(read.bytes().any(|b| (b'1'..=b'9').contains(&b)), !zero, "{shown} in reads {read:?}");
        h.get_by_role(Role::SpinButton).click();
        h.run();
        h.key_press(Key::Tab);
        h.run_steps(3);
        assert_eq!(h.state().to_bits(), stored.to_bits(), "a look stores nothing");
    }
}

/// A click into the field, no key but Enter or Tab: the stored number keeps each of its bits,
/// also where the field shows a rounded or a short text of it, and after a number was typed.
#[test]
fn a_field_that_is_left_as_it_was_stores_the_same_number() {
    let leave = |h: &mut Harness<'static, f64>, key| {
        let was = h.state().to_bits();
        h.get_by_role(Role::SpinButton).click();
        h.run();
        h.key_press(key);
        h.run_steps(3);
        assert_eq!(h.state().to_bits(), was, "{} became {} at {key:?}", f64::from_bits(was), h.state());
    };
    for key in [Key::Enter, Key::Tab] {
        for stored in [1e-12, -2.5e-11, 0.1234567, 0.0000001, 1.0 / 3.0, 12.345678901234567] {
            leave(&mut field(Unit::Millimeters, stored), key);
            leave(&mut field(Unit::Inches, stored), key);
        }
        for (unit, text) in [(Unit::Millimeters, "1e-12"), (Unit::Millimeters, "0.1234567"), (Unit::Inches, "0.12345"), (Unit::Inches, "1.234567")] {
            let mut h = field(unit, 25.0);
            h.get_by_role(Role::SpinButton).click();
            h.run();
            h.get_by_role(Role::SpinButton).type_text(text);
            h.run_steps(2);
            h.key_press(Key::Enter);
            h.run_steps(3);
            let stored = units::to_display(*h.state(), unit);
            let typed: f64 = text.parse().expect("a number");
            assert!((stored - typed).abs() < 0.00005, "{text} is stored as {stored}");
            assert!(unit == Unit::Inches || stored == typed, "{text} is stored as {stored}");
            leave(&mut h, key);
        }
    }
}
