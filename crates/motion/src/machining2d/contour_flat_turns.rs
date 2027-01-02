//! #8658: whether a run of a job has the flat turns of `contour_avoid_flat_turn`.
//!
//! The laws of the app read a path after the planner. So a job of the app gives each plan
//! its [`FlatTurns`]: [`FlatTurns::any`] tells whether a plan of the run made a turn, and
//! with [`FlatTurns::none`] no plan makes one.
//!
//! It goes with the "Do not touch" items as an argument ([`Beside`]), because the chains
//! of a sketch are planned on more than one thread. A call with the items alone has no
//! job, and has the turns.
//!
//! Provenance: our own rule; no vendor material consulted.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use camcraft_sim::verify::AvoidSpec;

#[derive(Default)]
struct Run {
    none: bool,
    made: AtomicBool,
}

/// The flat turns of one run of a job. A clone is the same run.
#[derive(Clone, Default)]
pub struct FlatTurns(Arc<Run>);

/// The "Do not touch" items of a contour, and the job that it is a plan of.
#[derive(Clone, Copy)]
pub struct Beside<'a> {
    pub(in crate::machining2d) spec: &'a AvoidSpec,
    turns: Option<&'a FlatTurns>,
}

impl<'a> From<&'a AvoidSpec> for Beside<'a> {
    fn from(spec: &'a AvoidSpec) -> Self {
        Self { spec, turns: None }
    }
}

impl<'a> Beside<'a> {
    /// The items.
    #[must_use]
    pub fn items(self) -> &'a AvoidSpec {
        self.spec
    }

    /// Whether the run has no turns.
    pub(in crate::machining2d) fn no_turns(self) -> bool {
        self.turns.is_some_and(|t| t.0.none)
    }

    /// A plan of the run made a turn, or says of one that it could not go in.
    pub(in crate::machining2d) fn turned(self) {
        if let Some(t) = self.turns {
            t.0.made.store(true, Ordering::Relaxed);
        }
    }
}

impl FlatTurns {
    /// A run with no flat turn.
    #[must_use]
    pub fn none() -> Self {
        Self(Arc::new(Run { none: true, ..Run::default() }))
    }

    /// `spec` for a plan of this run.
    #[must_use]
    pub fn beside<'a>(&'a self, spec: &'a AvoidSpec) -> Beside<'a> {
        Beside { spec, turns: Some(self) }
    }

    /// Whether a plan of this run made a turn, or noted one. Read it after the run: each
    /// thread of a plan has ended then. A turn of a plan that was made again counts too.
    #[must_use]
    pub fn any(&self) -> bool {
        self.0.made.load(Ordering::Relaxed)
    }
}
