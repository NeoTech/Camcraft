//! Where the controls of a row in a card have their identity from: the place of the row in the
//! page (the ids of the groups and parts round it), its whole name, and how many rows of that
//! name stood in the same place before it. On a card there is one row of a name in a place, and a
//! test holds that: with two, the one that is left when the other goes would take what the user
//! typed in it. A page that needs two gives each a place of its own (`push_id`). The open page
//! counts too, where two pages show the same rows (`on_page`), and the thing that the page edits. Not from the number of widgets that
//! were drawn: a label that gets a line of its own, a refusal or a note is a widget more, and the
//! field that the user types in would be another field.
//! Provenance: our own layout rule over egui's documented ids; no vendor material.

use std::cell::Cell;
use std::collections::HashMap;

use egui::{Id, Ui, UiBuilder};

/// How many rows of each name each place drew so far in a pass.
#[derive(Clone, Default)]
struct Counts {
    pass: u64,
    of: HashMap<Id, u32>,
}

thread_local! {
    /// The identity that the next row takes, where its caller paints the name itself.
    static OWN: Cell<Option<Id>> = const { Cell::new(None) };
    /// The page that is open, where more than one shows the same rows (`on_page`).
    static PAGE: Cell<u64> = const { Cell::new(0) };
    /// The row that draws its controls now, and how many number fields it has so far.
    static ROW: Cell<Option<(Id, usize)>> = const { Cell::new(None) };
    /// The next row has its words on two lines: it remembers another height than on one.
    static TWO_LINES: Cell<bool> = const { Cell::new(false) };
}

/// The identity of the next row `name` of `ui`.
#[must_use]
pub fn of(ui: &Ui, name: &str) -> Id {
    let base = ui.scope_id().with(("camcraft.form.row", name));
    let pass = ui.ctx().cumulative_pass_nr();
    let n = ui.ctx().data_mut(|d| {
        let counts = d.get_temp_mut_or_default::<Counts>(Id::unique("camcraft.form.row_counts"));
        if counts.pass != pass {
            counts.pass = pass;
            counts.of.clear();
        }
        let n = counts.of.entry(base).or_insert(0);
        let this = *n;
        *n = n.saturating_add(1);
        this
    });
    #[cfg(test)]
    if n > 0 {
        super::short_names::probe::twice(ui, name);
    }
    base.with(n)
}

/// The next row that is drawn is the row `id`, whatever its caption says.
pub fn is(id: Id) {
    OWN.set(Some(id));
}

/// The next row has what is in it on two lines (or not).
pub fn two_lines(two: bool) {
    TWO_LINES.set(two);
}

/// The identity of the row `label` that is drawn now, and the key of what it remembers.
pub(super) fn take(ui: &Ui, label: &str) -> (Id, Id) {
    let own = OWN.take().unwrap_or_else(|| of(ui, label));
    (own, if TWO_LINES.replace(false) { own.with("two lines") } else { own })
}

/// Draw `add` for the open page `page`. The page of a setup and the page of its stock show the same
/// rows: a number that is typed on one is not typed on the other.
pub fn on_page<R>(page: &str, add: impl FnOnce() -> R) -> R {
    let outer = PAGE.replace(Id::unique(page).value());
    let out = add();
    PAGE.set(outer);
    out
}

/// Draw the controls of the row `id` with `add`, which gets their identity: the row, the open page,
/// and the thing that the page edits (`fields::owner`). A text field of another operation is another
/// field: an undo of the keys never brings the text of the first one.
pub(super) fn controls<R>(ui: &mut Ui, id: Id, add: impl FnOnce(&mut Ui, Id) -> R) -> R {
    let own = id.with(("controls", crate::egui_app::fields::owner::id_of(ui)));
    let outer = ROW.replace(Some((own, 0)));
    let scope = own.with(PAGE.get());
    #[cfg(test)]
    super::short_names::probe::id(ui, scope, id);
    let out = add(ui, scope);
    ROW.set(outer);
    out
}

/// The identity of the next number field of the row that draws now, for what the page says of it
/// (`fields::refused`): it is one field on each page that shows the row.
pub fn field() -> Option<Id> {
    let (own, n) = ROW.get()?;
    ROW.set(Some((own, n.saturating_add(1))));
    Some(own.with(("field", n)))
}

/// Draw `add` with the identity `id`: it takes the same id in each layout of its row.
pub fn keep<R>(ui: &mut Ui, id: Id, add: impl FnOnce(&mut Ui) -> R) -> R {
    controls(ui, id, |ui, scope| ui.scope_builder(UiBuilder::new().scope_id(scope), add)).inner
}
