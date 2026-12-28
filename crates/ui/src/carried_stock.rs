//! The stock that a setup takes over from the setup before it, in the words of the page
//! and with its state: "As Setup1 leaves it", "Up to date with Setup1", "Out of date".
//! Words only: the generators, the simulation and the post have their own reading.
//! Provenance: our own page design; no vendor material.

use camcraft_app::setup_stock::{self, StockSource};
use camcraft_app::{model, setup};

use crate::operation_state::{OperationState, Word};
use crate::regenerate_actions::stale_of_setup;
use crate::state::State;

/// The choice of a stock that comes from the setup `prev`.
#[must_use]
pub(crate) fn as_left(prev: &str) -> String {
    format!("As {prev} leaves it")
}

/// The choice of a block of the setup's own.
pub(crate) const OWN: &str = "Its own stock";

/// What the block of a setup is that cannot take what `prev` leaves.
#[must_use]
pub(crate) fn raw_block(prev: &str) -> String {
    format!("This is the raw block. The cuts of {prev} are not in it.")
}

/// The choice of `setup` in words; `None` for the first setup.
#[must_use]
pub(crate) fn words(state: &State, setup: &str) -> Option<String> {
    let prev = setup_stock::previous(&state.world, setup)?;
    Some(if taken(state, Some(setup)) { as_left(&prev) } else { OWN.to_owned() })
}

/// Whether the setup `name` takes what the setup before it leaves.
#[must_use]
pub(crate) fn taken(state: &State, name: Option<&str>) -> bool {
    name.is_some_and(|n| setup_stock::effective(&state.world, n) == Some(StockSource::FromPrevious))
}

/// How a carried stock stands beside the setups that it comes from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Carry {
    /// Every cut before it is generated and current.
    Current(String),
    /// This setup has toolpaths that are older than their inputs, or that the last
    /// generation refused: what it leaves is not what it will leave.
    OutOfDate(String),
    /// This setup has operations without a toolpath: their cuts are not in it.
    Unfinished(String),
}

impl Carry {
    /// The state as the page writes it.
    #[must_use]
    pub(crate) fn words(&self) -> String {
        match self {
            Self::Current(prev) => format!("Up to date with {prev}"),
            Self::OutOfDate(_) => "Out of date".to_owned(),
            Self::Unfinished(prev) => format!("{prev} is not generated yet"),
        }
    }

    /// Why, for its hover.
    #[must_use]
    pub(crate) fn why(&self) -> String {
        match self {
            Self::Current(prev) => format!("Each cut of {prev} is generated and current"),
            Self::OutOfDate(prev) => format!("{prev} has toolpaths that are older than their inputs, or that were refused"),
            Self::Unfinished(prev) => format!("{prev} has operations without a toolpath: their cuts are not in this stock"),
        }
    }
}

/// The state of the stock that `name` takes over; `None` when it takes none. The setups
/// before it are read back to the one that starts from its own block.
#[must_use]
pub(crate) fn carry(state: &State, name: &str) -> Option<Carry> {
    let w = &state.world;
    let before = setup_stock::previous(w, name).filter(|_| taken(state, Some(name)))?;
    let order = setup::operation_order(w);
    let mut unfinished = None;
    let mut cur = name.to_owned();
    // Each step goes to an earlier setup, so this ends.
    while taken(state, Some(&cur)) {
        let Some(prev) = setup_stock::previous(w, &cur) else { break };
        for (_, e) in &order {
            if !model::operation_of(w, e).is_some_and(|op| setup::belongs(w, op.setup.as_deref(), &prev)) {
                continue;
            }
            match OperationState::read(state, e).word {
                Word::Stale | Word::Failed | Word::Blocked => return Some(Carry::OutOfDate(prev)),
                Word::Never => unfinished = unfinished.or(Some(prev.clone())),
                Word::PostRefused | Word::Incomplete | Word::Review | Word::UpToDate | Word::Suppressed => {}
            }
        }
        cur = prev;
    }
    Some(unfinished.map_or(Carry::Current(before), Carry::Unfinished))
}

/// The setups whose stock is older than a setup before them, each with that one: it has
/// toolpaths to regenerate. A path that was never made or was refused is told elsewhere.
#[must_use]
pub(crate) fn out_of_date(state: &State) -> Vec<(String, String)> {
    setup::names(&state.world)
        .into_iter()
        .filter_map(|name| match carry(state, &name)? {
            Carry::OutOfDate(prev) if !stale_of_setup(state, Some(&prev)).is_empty() => Some((name, prev)),
            _ => None,
        })
        .collect()
}
