//! The compact card of the operation pages: every row has one narrow label
//! column, the field or the dropdown takes the rest, and the rows are lower. With the
//! preference "Comfortable rows" the rows are taller, with more air between them.
//! It only sets the column and the row height of the seam's own kit rows
//! (`form`, `kit_row`, `kit_fill`); no row draws anything of its own here.
//! Provenance: our own layout rules over the SolidCraft kit's tokens and
//! egui's documented ui stack; no vendor material.

use std::cell::Cell;

use egui::{Align, Layout, Ui, UiBuilder, UiStackInfo, Vec2};

/// The label column, in points.
pub(super) const LABEL_W: f32 = 100.0;

/// The spacing of a card and of the headers over it, in points.
#[derive(Clone, Copy)]
pub struct Space {
    /// The height of a row's controls, and the gap to the next row.
    pub row: f32,
    pub gap: f32,
    /// The height of a group's header, the gap to its first row, and the gap
    /// under an open group.
    pub header: f32,
    pub first: f32,
    pub group: f32,
    /// The gap over the title of a part ("Clearance"), and the height of it.
    pub part: f32,
    pub title: f32,
    /// The height of a dim line under a field.
    pub note: f32,
    /// What the page keeps at each side beside the margin of its pane.
    pub side: f32,
}

/// The low rows: a row and its gap take 24.
const LOW: Space = Space { row: 22.0, gap: 2.0, header: 24.0, first: 2.0, group: 4.0, part: 0.0, title: 22.0, note: 14.0, side: 0.0 };
/// The preference "Comfortable rows": a row and its gap take 32.
const TALL: Space = Space { row: 28.0, gap: 4.0, header: 32.0, first: 4.0, group: 8.0, part: 4.0, title: 24.0, note: 16.0, side: 2.0 };
/// Where a chevron stands in a header, from its left edge, and where the words start.
pub const CHEVRON_X: f32 = 6.0;
pub const WORDS_X: f32 = 16.0;
/// The mark of a card in egui's ui stack. A popup is an area of its own, so
/// a menu that opens from a card is no card.
const TAG: &str = "camcraft.card";
/// The mark of a row that holds several controls.
const SEVERAL: &str = "camcraft.card.several";

thread_local! {
    /// The density of this frame: compact, or the preference "Comfortable rows".
    static COMPACT: Cell<bool> = const { Cell::new(true) };
}

/// The density of the cards from now on, read from the preference once a frame.
pub fn set_compact(compact: bool) {
    COMPACT.set(compact);
}

/// Whether the rows drawn now belong to a card with the low rows.
#[must_use]
pub fn compact(ui: &Ui) -> bool {
    COMPACT.get() && in_card(ui)
}

/// The spacing of this frame.
#[must_use]
pub fn space() -> Space {
    if COMPACT.get() { LOW } else { TALL }
}

/// Draw `add` as a card, in the density of this frame.
pub fn card<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    let sp = space();
    let mut t = solidcraft_theme::Tokens::get();
    t.control_height = sp.row;
    let _tokens = solidcraft_theme::scoped_panel_tokens(t);
    let info = UiStackInfo::default().with_tag(TAG);
    ui.scope_builder(UiBuilder::new().ui_stack_info(info), |ui| {
        ui.spacing_mut().item_spacing.y = sp.gap;
        ui.spacing_mut().interact_size.y = sp.row;
        // Its first note is no help of the row above the card.
        super::end_rows(ui);
        super::in_pane(ui, add)
    })
    .inner
}

/// Whether the rows drawn now belong to a card.
#[must_use]
pub fn in_card(ui: &Ui) -> bool {
    ui.stack().iter().any(|s| s.tags().contains(TAG))
}

/// The least column of the fields beside the labels: "Bottom of model" stands whole in its list.
const FIELD_W: f32 = 134.0;

/// Whether the rows drawn now stand in two lines: the label, and the controls under it over the
/// whole width. A user can drag a pane so narrow that the two columns have no room for a name or
/// for a number with its unit.
#[must_use]
pub fn stacks(ui: &Ui) -> bool {
    in_card(ui) && super::pane_cut(ui).width() < LABEL_W + super::kit_row::label_gap() + FIELD_W
}

/// Draw `add` as a row of several controls: a dropdown there keeps its own
/// width, so the field beside it has its room.
pub(super) fn several<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    let info = UiStackInfo::default().with_tag(SEVERAL);
    ui.scope_builder(UiBuilder::new().ui_stack_info(info), add).inner
}

/// Whether a dropdown drawn now fills the field column.
pub(super) fn fills(ui: &Ui) -> bool {
    in_card(ui) && !ui.stack().iter().any(|s| s.tags().contains(SEVERAL))
}

/// How a number stands in its field: at the left, half way up, in a card, also
/// where the ui draws downward. Elsewhere it is `other`.
pub fn number_layout(ui: &Ui, other: Layout) -> Layout {
    if in_card(ui) { Layout::left_to_right(Align::Center).with_main_align(Align::Min).with_main_justify(true).with_cross_justify(true) } else { other }
}

/// The size of a number field that fills the rest of a card's row but for
/// `after` points, which a control of the same row takes. `None` elsewhere.
pub fn number_size(ui: &Ui, after: f32) -> Option<Vec2> {
    in_card(ui).then(|| Vec2::new((ui.available_width() - after).max(super::kit_fill::FIELD_MIN_W), ui.spacing().interact_size.y))
}

/// The label column of a card's row `label`, where the row alone would take
/// `wide`: narrow, but never so narrow that it cuts a label while a short field
/// still has its room. Outside a card it is `wide`.
pub(super) fn label_width(ui: &Ui, label: &str, wide: f32) -> f32 {
    if !in_card(ui) {
        return wide;
    }
    let room = solidcraft_ui_kit::dimension(ui.available_width()) - super::kit_row::label_gap() - super::kit_fill::FIELD_MIN_W;
    LABEL_W.max(words_width(ui, super::short_names::painted(ui, label))).min(room.max(wide))
}

/// The width of `label` as a row writes it.
pub(super) fn words_width(ui: &Ui, label: &str) -> f32 {
    let t = solidcraft_theme::Tokens::get();
    let text = solidcraft_ui_text::tr_label(label).to_owned();
    ui.painter().layout_no_wrap(text, egui::FontId::proportional(t.font_label), t.dialog_label).size().x.ceil() + 1.0
}
