//! The setup page's stock source (#320): "As Setup1 leaves it" or "Its own stock", and
//! for the first one the size of the stock that comes in and its state. A pick queues
//! the undoable `SetSetupStockSource` (`CommandKind::SetSetupStockSource`); nothing here
//! writes the world. The first setup shows no choice, and a carry that the simulation
//! refuses is not offered: its reason is an Issues row (#6300).
//!
//! Provenance: our own page law (issue #320, #343's per-node behaviour);
//! no HSMWorks material consulted.

use egui::{RichText, Ui};

use camcraft_app::setup_stock::{self, Incoming, StockSource};
use camcraft_app::units;

use super::fields::combo;
use super::layout::prop_row;
use crate::carried_stock::{self, Carry};
use crate::state::{CommandKind, State};

/// Draw the stock-source choice of setup `name`.
pub(super) fn picker(ui: &mut Ui, state: &mut State, name: &str) {
    let (Some(prev), Some(now)) = (setup_stock::previous(&state.world, name), setup_stock::effective(&state.world, name))
    else {
        ui.label(RichText::new("The first setup has no setup before it to take stock from.").weak());
        return;
    };
    let refused = setup_stock::carry_refusal(&state.world, name).is_some();
    let as_left = carried_stock::as_left(&prev);
    // A refused carry is no choice; it shows while it is the one in force.
    let choices: Vec<(StockSource, &str)> = [(StockSource::FromPrevious, as_left.as_str()), (StockSource::Own, carried_stock::OWN)]
        .into_iter()
        .filter(|(s, _)| *s == StockSource::Own || !refused || now == StockSource::FromPrevious)
        .collect();
    let names: Vec<&str> = choices.iter().map(|(_, n)| *n).collect();
    let was = choices.iter().position(|(s, _)| *s == now).unwrap_or(0);
    let mut at = was;
    prop_row(ui, "Stock", |ui| combo(ui, "setup_stock_source_pick", &mut at, &names));
    if let Some((source, _)) = choices.get(at).filter(|_| at != was) {
        state.pending.push_back(CommandKind::SetSetupStockSource { setup: name.to_owned(), source: *source });
    }
    // #6300: a state word only; the reason and the way out are an Issues row (stock_reasons).
    match (refused, now) {
        (false, StockSource::FromPrevious) => taken_over(ui, state, name, &prev),
        (false, StockSource::Own) => {}
        (true, StockSource::FromPrevious) => {
            let ink = super::colorvision::text_inks(ui, &state.session_prefs).error;
            super::error_text::error_text(ui, ink, &cannot_carry(&prev));
        }
        (true, StockSource::Own) => {
            // A user took this block for a lost carry (#8226): say what it is.
            ui.add(egui::Label::new(carried_stock::raw_block(&prev)).wrap());
            ui.label(RichText::new(format!("Cannot take what {prev} leaves - see Issues")).weak());
        }
    }
}

/// The size of the stock that comes in and its state, with the way out.
fn taken_over(ui: &mut Ui, state: &mut State, name: &str, prev: &str) {
    let size = incoming_of(ui, state, name);
    size_row(ui, state, prev, &size);
    let carry = carried_stock::carry(state, name).filter(|c| size.is_ok() || !matches!(c, Carry::Current(_)));
    let regenerate = carry.and_then(|carry| {
        let stale = match &carry {
            Carry::OutOfDate(of) => Some(of.clone()).filter(|of| !crate::regenerate_actions::stale_of_setup(state, Some(of)).is_empty()),
            Carry::Current(_) | Carry::Unfinished(_) => None,
        };
        let warn = super::colorvision::text_inks(ui, &state.session_prefs).warn;
        prop_row(ui, "State", |ui| {
            ui.horizontal(|ui| {
                let words = RichText::new(carry.words());
                let words = if matches!(carry, Carry::Current(_)) { words } else { words.color(warn) };
                ui.label(words).on_hover_text(carry.why());
                stale.filter(|of| ui.link("Regenerate \u{203a}").on_hover_text(format!("Generate the operations of {of} that are out of date again")).clicked())
            })
            .inner
        })
    });
    if let Some(of) = regenerate {
        crate::regenerate_actions::regenerate_stale_of_setup(state, Some(&of));
    }
    if let Err(why) = &size {
        ui.label(RichText::new(not_known(why)).weak());
    }
}

/// The size of the stock that comes in; where it stands and its volume on hover.
fn size_row(ui: &mut Ui, state: &State, prev: &str, got: &Result<Incoming, String>) {
    let u = state.units();
    let len = |v: f64| units::len(v, u, 3);
    prop_row(ui, "Size", |ui| match got {
        Ok(i) => {
            // Two decimals, as the Browser: the measure is as coarse as a cell of the grid.
            let [x, y, z] = [0, 1, 2].map(|a| super::browser_stock_dims::dim(i.max[a] - i.min[a], u));
            let place = |a: usize, axis: &str| format!("{axis} {} .. {}", len(i.min[a]), len(i.max[a]));
            ui.label(format!("{x} \u{d7} {y} \u{d7} {z} {}", u.suffix())).on_hover_text(format!(
                "The box around what {prev} leaves: {}, {}, {} {}\nIts volume: {} {}",
                place(0, "X"),
                place(1, "Y"),
                place(2, "Z"),
                u.suffix(),
                units::vol(i.volume, u, 1),
                u.vol_suffix()
            ));
        }
        Err(_) => {
            ui.label(RichText::new("Not known yet").weak());
        }
    });
}

/// The words for a stock that the setup takes and cannot get.
pub(super) fn cannot_carry(prev: &str) -> String {
    format!("Cannot carry what {prev} leaves - see Issues")
}

/// The words for a stock that cannot be measured yet.
pub(super) fn not_known(why: &str) -> String {
    format!("Incoming stock not known yet: {why}")
}

/// The incoming stock's box and volume, measured once per document
/// version (the program sim is not run every frame): the viewport
/// sheet's measurement when it stands (#406), else measured here.
pub(super) fn incoming_of(ui: &Ui, state: &State, name: &str) -> Result<Incoming, String> {
    let id = egui::Id::unique(("setup_incoming_stock", name.to_owned(), state.doc_version));
    // #406: the viewport's sheet measured this version already - one sim.
    let cached = crate::incoming_view::measured(state, name).or_else(|| ui.ctx().data(|d| d.get_temp(id)));
    cached.unwrap_or_else(|| {
        let v = setup_stock::incoming(&state.world, name);
        ui.ctx().data_mut(|d| d.insert_temp(id, v.clone()));
        v
    })
}
