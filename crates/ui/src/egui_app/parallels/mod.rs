//! The user's own parallels under a stock in a vise: the "Parallels" row of the vise, with
//! the height of the stock over the jaws beside each pair, the free sizes, and the pairs
//! that come close to a typed height. Each choice is one `RaiseInVise`; the page only shows
//! what the app's fit says (`parallels_in_vise`), read once for each change of the document.
//! Provenance: our own rows over this repo's parallels fit; parallels under a part in a
//! vise are public shop practice.

mod dialog;
mod editor;
pub(super) use dialog::{body as dialog_rows, read as dialog_room};
pub(crate) use editor::Set;

use std::sync::{Arc, Mutex};

use camcraft_app::accessory::Accessory;
use camcraft_app::commands::parallels_in_vise::{Choice, choice};
use camcraft_app::commands::vise_raise::Under;
use camcraft_app::fixture_library::{ParallelSize, matching_parallel};
use camcraft_app::units::{self, Unit};
use egui::Ui;

use super::layout::{self, note, prop_row};
use super::vise_card::field;
use crate::state::{CommandKind, HoldingCmd, HoldingField, State};

pub(crate) const ROW: &str = "Parallels";
pub(crate) const NONE: &str = "None";
pub(crate) const OTHER: &str = "Other height…";
pub(crate) const EDIT: &str = "Edit my parallels…";
pub(crate) const EXAMPLE: &str = "Example set, change it to yours";
/// What a chosen pair does, on the row of the vise.
pub(crate) const KEEPS: &str = "Stock edits keep this pair. Above follows.";
const BAR_LENGTH: f64 = 6.0 * 25.4;

/// What the vise takes, as the document stands, and each answer that was asked.
pub(crate) struct Shown {
    choice: Result<Choice, String>,
    answers: Mutex<Vec<(ParallelSize, Result<f64, String>)>>,
}

/// So many answers are kept: a drag of a size asks for one more each frame.
const KEPT: usize = 64;

impl Shown {
    /// How far the stock stands over the jaws on the bars `p`.
    fn above(&self, p: ParallelSize) -> Result<f64, String> {
        let choice = self.choice.as_ref().map_err(Clone::clone)?;
        let Ok(mut all) = self.answers.lock() else { return choice.room.above(p) };
        if let Some((_, said)) = all.iter().find(|(q, _)| *q == p) {
            return said.clone();
        }
        if all.len() >= KEPT {
            all.clear();
        }
        let said = choice.room.above(p);
        all.push((p, said.clone()));
        said
    }

    fn pair(&self) -> Option<ParallelSize> {
        size(self.choice.as_ref().ok()?.pair.as_ref()?)
    }

    /// The bars that give `above`, by the height of the stock alone.
    fn height_for(&self, above: f64) -> Option<f64> {
        self.choice.as_ref().ok()?.room.on_floor().ok().map(|floor| above - floor)
    }
}

/// The document, its state and the setup.
type Doc = (u64, u64, Option<u64>, Option<String>);

/// The vises of the setup that was drawn last.
#[derive(Default)]
pub(crate) struct Rooms(Option<(Doc, Vec<OfVise>)>);

type OfVise = (String, Arc<Shown>);

/// What vise `name` in `setup` takes now.
fn shown(state: &mut State, name: &str, setup: Option<&str>) -> Arc<Shown> {
    let doc = (state.history.identity(), state.doc_version, state.history.top_id(), setup.map(str::to_owned));
    let rooms = &mut state.holding.rooms.0;
    if rooms.as_ref().is_none_or(|(of, _)| *of != doc) {
        *rooms = Some((doc, Vec::new()));
    }
    if let Some(there) = rooms.as_ref().and_then(|(_, all)| all.iter().find(|(n, _)| n == name)) {
        return Arc::clone(&there.1);
    }
    let _span = crate::frame_cost::span("ui/properties.setup.parallels");
    let new = Arc::new(Shown { choice: choice(&state.world, setup, name), answers: Mutex::default() });
    if let Some((_, all)) = &mut state.holding.rooms.0 {
        all.push((name.to_owned(), Arc::clone(&new)));
    }
    new
}

fn short(mm: f64, u: Unit) -> String {
    let text = units::len(mm, u, 3);
    if text.contains('.') { text.trim_end_matches('0').trim_end_matches('.').to_owned() } else { text }
}

fn label(h: f64, u: Unit) -> String {
    format!("{} {}", short(h, u), u.suffix())
}

fn section(p: ParallelSize, u: Unit) -> String {
    let len = p.length.map(|v| format!(" \u{d7} {}", short(v, u))).unwrap_or_default();
    format!("{} \u{d7} {}{len} {}", short(p.height, u), short(p.thickness, u), u.suffix())
}

fn size(a: &Accessory) -> Option<ParallelSize> {
    let Accessory::Parallels { height, thickness, length, .. } = *a else { return None };
    Some(ParallelSize { height, thickness, length: Some(length) })
}

/// "5.000 above the jaws", "3.000 below the jaws".
fn projection(above: f64, u: Unit) -> String {
    let side = if above < 0.0 { "below" } else { "above" };
    format!("{} {side} the jaws", units::len(above.abs(), u, 3))
}

/// The lengths in a reason of the app are mm: in an inch document they read in inches.
fn said(why: &str, u: Unit) -> String {
    if u == Unit::Millimeters {
        return why.to_owned();
    }
    let words: Vec<&str> = why.split(' ').collect();
    let mut out: Vec<String> = Vec::new();
    let mut i = 0;
    while let Some(word) = words.get(i) {
        match (word.parse::<f64>(), words.get(i.saturating_add(1))) {
            (Ok(mm), Some(unit)) if unit.trim_end_matches([',', '.', ')']) == "mm" => {
                out.push(units::len(mm, u, 3));
                out.push(unit.replacen("mm", u.suffix(), 1));
                i = i.saturating_add(2);
            }
            _ => {
                out.push((*word).to_owned());
                i = i.saturating_add(1);
            }
        }
    }
    out.join(" ")
}

pub(super) enum Pick {
    Floor,
    Pair(ParallelSize),
    Other,
}

/// The pair of the list that gives the typed height: it is what the user has. Each pair is
/// asked, because a cut stock can lie higher on the bars than its lowest point.
fn typed(set: &Set, fit: &Shown, above: f64) -> Option<ParallelSize> {
    let mut best: Option<(f64, ParallelSize)> = None;
    for &p in &set.rows {
        let Ok(gives) = fit.above(p) else { continue };
        let off = above - gives;
        if matching_parallel(&[p], p.height + off).is_some() && best.is_none_or(|(o, _)| off.abs() < o) {
            best = Some((off.abs(), p));
        }
    }
    // A pair with the right height that the vise does not take is refused by its name, and
    // no other one goes in its place.
    best.map(|(_, p)| p).or_else(|| matching_parallel(&set.rows, fit.height_for(above)?).filter(|&p| fit.above(p).is_err()))
}

/// The number typed at "Above the jaws" of vise `name`: a pair of the list that gives it.
pub(super) fn matching(state: &mut State, name: &str, setup: Option<&str>, above: f64) -> Option<ParallelSize> {
    let fit = shown(state, name, setup);
    typed(&state.workholding.parallels, &fit, above)
}

fn menu(ui: &mut Ui, set: &mut Set, fit: &Shown, u: Unit, now: &str) -> Option<Pick> {
    let (mut pick, mut edit) = (None, false);
    prop_row(ui, ROW, |ui| {
        let w = ui.available_width();
        let r = layout::kit_menu(ui, "parallel-size", now, w, |ui| {
            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
            if ui.add_enabled_ui(fit.pair().is_some(), |ui| ui.selectable_label(now == NONE, NONE)).inner.clicked() {
                pick = Some(Pick::Floor);
            }
            if set.starter && set.error.is_none() {
                edit = ui.add_enabled(set.can_edit(), egui::Button::selectable(false, egui::RichText::new(EXAMPLE).small())).clicked();
            }
            for (i, &p) in set.rows.iter().enumerate() {
                let twin = |q: Option<&ParallelSize>| q.is_some_and(|q| q.height == p.height);
                let repeated = twin(set.rows.get(i.wrapping_sub(1))) || twin(set.rows.get(i.saturating_add(1)));
                let words = if repeated { section(p, u) } else { label(p.height, u) };
                let row = match fit.above(p) {
                    Ok(above) => {
                        let result = egui::RichText::new(projection(above, u)).small().weak();
                        ui.add(egui::Button::selectable(false, words).right_text(result))
                    }
                    Err(why) => ui.add_enabled(false, egui::Button::selectable(false, format!("{words} \u{b7} {}", said(&why, u)))),
                };
                if row.on_hover_text(section(p, u)).clicked() {
                    pick = Some(Pick::Pair(p));
                }
            }
            if ui.selectable_label(false, OTHER).clicked() {
                pick = Some(Pick::Other);
            }
            edit |= ui.add_enabled(set.can_edit(), egui::Button::selectable(false, EDIT)).clicked();
        });
        layout::name_by_row(ui, r)
    });
    if edit {
        set.edit(u);
    }
    if let Some(why) = &set.error {
        super::error_text::error_text(ui, ui.visuals().error_fg_color, why);
    }
    pick
}

/// The two pairs of the list that come closest to bars `h` high.
fn suggestions(ui: &mut Ui, set: &Set, fit: &Shown, u: Unit, h: f64) -> Option<ParallelSize> {
    let mut near: Vec<(ParallelSize, f64)> = set.rows.iter().filter_map(|&p| Some((p, fit.above(p).ok()?))).collect();
    near.sort_by(|a, b| (a.0.height - h).abs().total_cmp(&(b.0.height - h).abs()));
    near.truncate(2);
    let same = matches!(near.as_slice(), [(a, _), (b, _)] if a.height == b.height);
    let mut pick = None;
    for (p, above) in near {
        let height = if same { section(p, u) } else { label(p.height, u) };
        if layout::small_button(ui, format!("{height}: {}", projection(above, u))).on_hover_text(section(p, u)).clicked() {
            pick = Some(p);
        }
    }
    pick
}

/// The free sizes of the bars, for a pair that is not in the list. Until it has a height
/// the thickness and the length are only a draft.
fn free(ui: &mut Ui, state: &mut State, name: &str, setup: Option<&str>, pair: Option<ParallelSize>) {
    let Some(p) = pair.or_else(|| state.holding.other.as_ref().filter(|(v, _)| v == name).map(|(_, p)| *p)) else { return };
    field(ui, state, name, setup, "Other height", HoldingField::BarHeight, p.height);
    field(ui, state, name, setup, "Bar thickness", HoldingField::BarThickness, p.thickness);
    field(ui, state, name, setup, "Bar length", HoldingField::BarLength, p.length.unwrap_or(BAR_LENGTH));
}

/// A free size that the page gave, once it is complete: the bars go under the stock.
pub(super) fn sized(state: &mut State, name: &str, setup: Option<&str>, what: HoldingField, v: f64) -> Option<Under> {
    let pair = shown(state, name, setup).pair();
    let draft = state.holding.other.as_ref().filter(|(n, _)| n == name).map(|(_, p)| *p);
    let mut p = pair.or(draft)?;
    match what {
        HoldingField::BarHeight => p.height = v,
        HoldingField::BarThickness => p.thickness = v,
        HoldingField::BarLength => p.length = Some(v),
        HoldingField::Opening | HoldingField::Above => return None,
    }
    if pair.is_none() {
        // A height that is refused is not kept: the sizes are.
        let height = 0.0;
        state.holding.other = Some((name.to_owned(), ParallelSize { height, ..p }));
        if p.height == height {
            return None;
        }
    }
    Some(Under::Pair(p))
}

/// The rows over "Above the jaws" of vise `name`: which bars lie under the stock.
pub(super) fn rows(ui: &mut Ui, state: &mut State, name: &str, setup: Option<&str>) {
    let u = state.units();
    let fit = shown(state, name, setup);
    if let Err(why) = &fit.choice {
        note(ui, format!("{ROW}: {}.", said(why, u)));
        return;
    }
    let path = state.fixture_library_path();
    let set = &mut state.workholding.parallels;
    set.refresh(path);
    let pair = fit.pair();
    let now = pair.map_or_else(|| NONE.to_owned(), |p| label(p.height, u));
    let pick = ui.push_id(("parallels", name), |ui| menu(ui, set, &fit, u, &now)).inner;
    match pick {
        Some(Pick::Other) => {
            let new = ParallelSize { height: 0.0, thickness: 8.0, length: None };
            state.holding.other = Some((name.to_owned(), new));
        }
        Some(Pick::Floor) => lay(state, name, setup, Under::Floor),
        Some(Pick::Pair(p)) => lay(state, name, setup, Under::Pair(p)),
        None => {}
    }
    if state.holding.other.as_ref().is_some_and(|(v, _)| v == name) {
        free(ui, state, name, setup, pair);
    }
}

/// Under the numbers of vise `name`: what a chosen pair does, or the pairs that come
/// closest to the height that was typed.
pub(super) fn after(ui: &mut Ui, state: &mut State, name: &str, setup: Option<&str>) {
    let fit = shown(state, name, setup);
    let (Ok(choice), Some(pair)) = (&fit.choice, fit.pair()) else { return };
    if choice.chosen {
        note(ui, KEEPS);
        return;
    }
    let u = state.units();
    if let Some(p) = suggestions(ui, &state.workholding.parallels, &fit, u, pair.height) {
        lay(state, name, setup, Under::Pair(p));
    }
}

fn lay(state: &mut State, name: &str, setup: Option<&str>, under: Under) {
    state.holding.other = None;
    let cmd = HoldingCmd::Lay { setup: setup.map(str::to_owned), vise: name.to_owned(), under };
    state.pending.push_back(CommandKind::Holding(cmd));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reason_reads_in_the_unit_of_the_document() {
        let why = "two 8.000 mm parallels do not fit in the vise's 12.700 mm jaw opening";
        assert_eq!(said(why, Unit::Millimeters), why);
        assert_eq!(said(why, Unit::Inches), "two 0.31496 in parallels do not fit in the vise's 0.50000 in jaw opening");
    }
}
