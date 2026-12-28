//! "Values from" on the feeds page: the record of the tool's cutting data that
//! matches the stock material, and whether the speed and the feed of the
//! operation are that record's. It reads the same row that the seeds take
//! (`cutting_rows::row_in`) and writes nothing. It compares values: a number
//! that is not the record's can be typed or come from another tool, so the
//! line does not say which.
//! Provenance: our own row over our own tool table; no HSMWorks material
//! involved.

use egui::Ui;

use camcraft_app::schema::Operation;
use camcraft_app::tool_cutting_rows::material_label;
use camcraft_app::tools::{Tool, WorkMaterial};
use camcraft_app::units::{self, Unit};
use camcraft_app::{cutting, cutting_rows};

use super::layout::{list_row_wrapped, prop_row_hint};
use crate::state::State;

/// What the row says of a tool without a table.
pub(crate) const NO_RECORD: &str = "no row in the tool";

/// The record in force, in words: the material, and why it is not the stock's.
#[must_use]
pub(crate) fn record_words(tool: &Tool, material: Option<WorkMaterial>) -> String {
    match (cutting_rows::row_in(tool, material), material) {
        (None, _) => NO_RECORD.to_owned(),
        (Some(r), Some(m)) if r.material.is_none() => format!("{} (no row for {})", material_label(None), m.label()),
        (Some(r), _) => material_label(r.material).to_owned(),
    }
}

/// How the numbers of the operation stand to the record.
#[must_use]
pub(crate) fn value_words(op: &Operation, tool: &Tool, material: Option<WorkMaterial>, u: Unit) -> Option<String> {
    let r = cutting_rows::row_in(tool, material)?;
    let from = format!("the {} row", material_label(r.material));
    let unit = u.feed_suffix();
    let rpm = op.spindle_rpm.unwrap_or(tool.rpm);
    let speed = if same(rpm, r.rpm) { format!("Speed: value from {from}") } else { format!("Speed: {rpm:.0} rpm, {from} has {:.0}", r.rpm) };
    let feed = cutting::feed_of(&op.params)?;
    let feed = if same(feed, r.feed) { format!("Feed: value from {from}") } else { format!("Feed: {} {unit}, {from} has {}", units::feed(feed, u), units::feed(r.feed, u)) };
    Some(format!("{speed} \u{b7} {feed}"))
}

fn same(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

/// The "Values from" row of the feeds page. The whole comparison is the hover.
pub(super) fn row(ui: &mut Ui, state: &State, op: &Operation, tool: &Tool, material: Option<WorkMaterial>) {
    let u = state.units();
    let whole = [Some(record_words(tool, material)), value_words(op, tool, material, u)].into_iter().flatten().collect::<Vec<_>>().join("\n");
    prop_row_hint(ui, "Values from", &whole, |ui| list_row_wrapped(ui, record_words(tool, material)));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tool_without_a_row_for_the_material_says_so() {
        let tool = camcraft_app::tools::catalog().into_iter().next().expect("catalog tool").1;
        let mut bare = tool;
        bare.cutting.clear();
        assert_eq!(record_words(&bare, Some(WorkMaterial::MildSteel)), "Unknown (no row for Mild steel)");
    }
}
