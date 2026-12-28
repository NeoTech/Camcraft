//! The parallels in "Add accessory…": the same list, the same answers and the same command
//! as on the row of the vise. The draft becomes one step at "Place".
//! Provenance: our own rows over this repo's parallels fit.

use std::sync::Arc;

use camcraft_app::accessory::Accessory;
use camcraft_app::units::Unit;
use egui::Ui;

use super::{KEEPS, NONE, Pick, Set, Shown, label, menu, said, shown, size, suggestions, typed};
use crate::egui_app::fields::num_row;
use crate::egui_app::layout::{note, prop_row};
use crate::state::{AccessoryDraft, BarsFrom, FixtureLibDialog, State};

/// What the vise of the open draft takes; `None` for a draft that goes in no vise.
pub(crate) fn read(state: &mut State) -> Option<Arc<Shown>> {
    let Some(FixtureLibDialog::Accessory(d)) = &state.fixture_lib else { return None };
    let vise = d.in_vise.clone().filter(|_| matches!(d.params, Accessory::Parallels { .. }))?;
    let setup = (!d.setup.is_empty()).then(|| d.setup.clone());
    let path = state.fixture_library_path();
    state.workholding.parallels.refresh(path);
    Some(shown(state, &vise, setup.as_deref()))
}

/// The rows of the fit in a vise. The sizes of the bars stand under them (`dims_grid`).
pub(crate) fn body(ui: &mut Ui, u: Unit, d: &mut AccessoryDraft, set: &mut Set, fit: Option<&Shown>) {
    let fit = fit.filter(|f| f.choice.is_ok());
    d.pair_there = fit.is_some_and(|f| f.pair().is_some());
    let Some((fit, now)) = fit.zip(size(&d.params)) else {
        // Why no pair goes in it is said at "Place", as for each other refusal.
        d.bars = BarsFrom::Fit;
        prop_row(ui, "Stock top over the jaws", |ui| num_row(ui, u, &mut d.above));
        return;
    };
    let words = match d.bars {
        BarsFrom::Fit => fit.height_of(d).map_or_else(|| "Check fit".to_owned(), |h| label(h, u)),
        BarsFrom::Chosen => label(now.height, u),
        BarsFrom::Floor => NONE.to_owned(),
    };
    let mut pick = menu(ui, set, fit, u, &words);
    match d.bars {
        BarsFrom::Fit => {}
        BarsFrom::Chosen => d.above = fit.above(now).unwrap_or(d.above),
        BarsFrom::Floor => d.above = fit.height_for(0.0).map_or(d.above, |h| -h),
    }
    let before = d.above;
    prop_row(ui, "Stock top over the jaws", |ui| num_row(ui, u, &mut d.above));
    if d.above.to_bits() != before.to_bits() {
        d.bars = BarsFrom::Fit;
        pick = typed(set, fit, d.above).map(Pick::Pair);
    }
    if d.bars == BarsFrom::Fit
        && pick.is_none()
        && let Some(h) = fit.height_for(d.above)
    {
        pick = suggestions(ui, set, fit, u, h).map(Pick::Pair);
    }
    match pick {
        Some(Pick::Floor) => d.bars = BarsFrom::Floor,
        Some(Pick::Pair(p)) => {
            d.params = p.accessory();
            d.bars = BarsFrom::Chosen;
        }
        Some(Pick::Other) => d.bars = BarsFrom::Chosen,
        None => {}
    }
    match d.bars {
        BarsFrom::Fit => {
            if let Some(high) = fit.height_of(d)
                && let Accessory::Parallels { height, .. } = &mut d.params
            {
                *height = high;
            }
        }
        BarsFrom::Chosen => {
            note(ui, KEEPS);
            if let Some(why) = size(&d.params).and_then(|p| fit.above(p).err()) {
                note(ui, format!("These bars do not go in it: {}.", said(&why, u)));
            }
        }
        BarsFrom::Floor => {}
    }
}

impl Shown {
    /// How high the bars of the draft are when the stock stands as typed.
    fn height_of(&self, d: &AccessoryDraft) -> Option<f64> {
        self.choice.as_ref().ok()?.room.height(size(&d.params)?, d.above).ok()
    }
}
