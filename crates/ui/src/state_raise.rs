//! What lies under the stock in a vise: one `RaiseInVise`, from the row of the vise and
//! from "Add accessory…".
//! Provenance: our own glue over this repo's parallels fit.

use camcraft_app::commands::CommandError;
use camcraft_app::commands::vise_raise::{RaiseInVise, Under};

use super::vise_ui::{moved_words, table_words};
use super::{FixtureLibDialog, State};
use crate::egui_app::vise_card;

impl State {
    pub(super) fn raise_in_vise(&mut self, setup: Option<&str>, vise: &str, under: Under) -> Result<String, CommandError> {
        let raise = RaiseInVise::on(&self.world, setup, vise, under)?;
        let u = self.units();
        let len = |v: f64| format!("{} {}", camcraft_app::units::len(v, u, 3), u.suffix());
        let asked = match under {
            Under::Above(above) | Under::Fit(_, above) => Some(above),
            Under::Pair(_) | Under::Floor => raise.above(),
        };
        let stands = match asked {
            Some(above) if above < 0.0 => format!("the stock lies {} under the top of the jaws, ", len(-above)),
            Some(above) => format!("the stock stands {} over the jaws, ", len(above)),
            None => String::new(),
        };
        let line = format!("{stands}{}", vise_card::raised_words(self, &raise));
        let all = raise.moved().to_vec();
        self.edit_fixture(raise);
        let moved = format!("{}{}", moved_words(&all), table_words(self, setup, &all));
        self.holding.said = Some((self.step(), vec![(vise.to_owned(), line.clone())]));
        if matches!(self.fixture_lib, Some(FixtureLibDialog::Accessory(_))) {
            self.fixture_lib = None;
        }
        Ok(format!("{vise}: {line}{moved}"))
    }
}
