//! Display cache for the committed 2D Pocket's existing fit advice (#3859).
//! Provenance: our own pocket-fit advice and display-cache rules.

use std::cell::{Cell, RefCell};
use std::time::Duration;

use camcraft_app::clock::Instant;
use camcraft_app::machine::{self, Kind};
use camcraft_app::operation::{self, OpParams};
use camcraft_app::schema::Operation;
use camcraft_app::stock::StockShape;
use camcraft_app::tool_body::{self, BodyFrame};
use camcraft_app::tools::Tool;
use camcraft_app::units::{self, Unit};
use camcraft_app::{model, rest, setup};
use flecs_ecs::prelude::World;

use super::Key;

#[derive(PartialEq)]
struct Inputs {
    geometry: Key,
    stock: Option<StockShape>,
    machine: Kind,
    carried_stock: Option<u64>,
    name: String,
    operation: Operation,
    tool: Option<Tool>,
    holder: Option<(BodyFrame, bool)>,
    unit: Unit,
}

impl Inputs {
    /// Whether `now` is the same question with other numbers of the page.
    fn only_numbers_differ(&self, now: &Self) -> bool {
        let same = self.geometry == now.geometry && self.stock == now.stock && self.machine == now.machine && self.carried_stock == now.carried_stock;
        let operation = Operation { params: now.operation.params.clone(), ..self.operation.clone() };
        same && self.name == now.name && self.tool == now.tool && self.holder == now.holder && self.unit == now.unit && operation == now.operation
    }
}

/// An answer that is kept, and the time that it took.
struct Kept {
    inputs: Inputs,
    note: Option<String>,
    took: Duration,
}

/// Who asks. A page with an edit of its boundary asks for both in each frame.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Asks {
    /// The operation as the document has it.
    Stored,
    /// The operation as its page shows it, with the edits that are not applied yet.
    Page {
        /// A number of the page is pulled now.
        pulled: bool,
    },
}

/// What is known of the fit.
pub(crate) struct Answer {
    pub note: Option<String>,
    /// The note is of the number before the pull: the new one is checked at its end.
    pub waits: bool,
}

/// An answer that took no longer than this is made again in each frame of a pull: half of a frame.
const LIVE: Duration = Duration::from_millis(8);

thread_local! {
    static MEMO: RefCell<[Option<Kept>; 2]> = const { RefCell::new([None, None]) };
    static BUILDS: Cell<u64> = const { Cell::new(0) };
    /// The page on which a number is pulled in this frame.
    static PULLED: RefCell<Option<String>> = const { RefCell::new(None) };
    /// The time that each answer takes, for the tests.
    #[cfg(test)]
    static TAKES: Cell<Option<Duration>> = const { Cell::new(None) };
}

/// Told at the start of each frame: the page on which a number is pulled. It is none as soon as
/// the pull ends, in whatever way.
pub(crate) fn pulled_on(page: Option<String>) {
    PULLED.set(page);
}

/// Whether a number of the page `page` is pulled in this frame.
pub(crate) fn is_pulled(page: impl FnOnce() -> String) -> bool {
    PULLED.with_borrow(|p| p.as_ref().is_some_and(|p| *p == page()))
}

/// The advice for `op`, the operation `name`, as `asks` has it. While a number is pulled, an
/// answer that takes long waits for the end of the pull. Generate judges for itself at each time.
pub(crate) fn advice(world: &World, name: &str, op: &Operation, asks: Asks) -> Answer {
    let known = |note| Answer { note, waits: false };
    if !matches!(op.params, OpParams::Pocket { .. }) {
        return known(None);
    }
    let setup = op.setup.as_deref();
    let geometry = Key::of(world, setup, op.params.tilt());
    let tool = model::find_by_name(world, &op.tool);
    let inputs = Inputs {
        geometry,
        stock: setup::stock_entity(world, setup).and_then(|e| model::stock_def_of(world, &e)),
        machine: machine::kind_of_setup(world, setup),
        // A refused carry stops job collection before it can return advice.
        carried_stock: rest::carried_digest(world, name, setup),
        name: name.to_owned(),
        operation: op.clone(),
        tool: tool.as_ref().and_then(|e| model::tool_of(world, e)),
        // Job collection checks the holder's envelope, which can change without a tool edit.
        holder: tool
            .and_then(|e| tool_body::body_of(world, &e))
            .map(|body| (body.frame, body.machine_default)),
        unit: units::of(world),
    };
    MEMO.with(|memo| {
        let mut memo = memo.borrow_mut();
        if let Some(kept) = memo.iter().flatten().find(|k| k.inputs == inputs) {
            return known(kept.note.clone());
        }
        let place = usize::from(asks != Asks::Stored);
        let last = memo.get(place).and_then(Option::as_ref);
        if asks == (Asks::Page { pulled: true })
            && let Some(last) = last.filter(|k| k.took > LIVE && k.inputs.only_numbers_differ(&inputs))
        {
            return Answer { note: last.note.clone(), waits: true };
        }
        let _span = crate::frame_cost::span("display/pocket_fit.advice");
        BUILDS.with(|n| n.set(n.get().saturating_add(1)));
        let from = Instant::now();
        let note = operation::pocket_fit_advice_of(world, name, op);
        let took = from.elapsed();
        #[cfg(test)]
        let took = TAKES.get().unwrap_or(took);
        if let Some(place) = memo.get_mut(place) {
            *place = Some(Kept { inputs, note: note.clone(), took });
        }
        known(note)
    })
}

#[cfg(test)]
pub(crate) fn builds() -> u64 {
    BUILDS.with(Cell::get)
}

/// From now on each answer takes `took`.
#[cfg(test)]
pub(crate) fn takes(took: Duration) {
    TAKES.set(Some(took));
}
