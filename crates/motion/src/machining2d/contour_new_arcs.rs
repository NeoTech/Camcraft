//! #8738: when the new arcs of `contour_avoid_arcs` go into the path of a job.
//!
//! The app plans on after the generator gave a path: it reads the stock along that path
//! and plans again with it. An arc is read a little wider than the lines below it, so an
//! arc could change the plan. So a job of the app gives each plan its [`NewArcs`]: the
//! generator gives the path with its lines and keeps the arcs there, and
//! [`NewArcs::given`] puts them into the complete path. What the app plans is then the
//! plan with the lines.
//!
//! The laws of the job read the path after that. With [`NewArcs::none`] the job has no
//! new arcs, so the app can ask what the laws say of the lines.
//!
//! It goes with the "Do not touch" items as an argument ([`Beside`]), because the chains
//! of a sketch are planned on more than one thread. A call with the items alone has no
//! job, and gets its arcs at once.
//!
//! Provenance: our own rule; no vendor material consulted.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use camcraft_sim::verify::AvoidSpec;

use crate::cl::{Move, Toolpath};

use super::{Swap, cut_end, splice};

/// The lines of one cut, and its new arcs by their place in it, or none.
type Kept = (Vec<Move>, Vec<Swap>);

#[derive(Default)]
struct Run {
    none: bool,
    cuts: Mutex<Vec<Kept>>,
    given: AtomicBool,
}

/// The new arcs of one run of a job. A clone is the same run.
#[derive(Clone, Default)]
pub struct NewArcs(Arc<Run>);

/// The "Do not touch" items of a contour, and the job that takes its new arcs.
#[derive(Clone, Copy)]
pub struct Beside<'a> {
    pub(in crate::machining2d) spec: &'a AvoidSpec,
    job: Option<&'a NewArcs>,
}

impl<'a> From<&'a AvoidSpec> for Beside<'a> {
    fn from(spec: &'a AvoidSpec) -> Self {
        Self { spec, job: None }
    }
}

impl<'a> Beside<'a> {
    /// The items.
    #[must_use]
    pub fn items(self) -> &'a AvoidSpec {
        self.spec
    }

    /// The items of a call with no job.
    pub(in crate::machining2d) fn alone(self) -> Option<&'a AvoidSpec> {
        self.job.is_none().then_some(self.spec)
    }

    /// Whether no new arc is asked for.
    pub(super) fn none_asked(self) -> bool {
        self.job.is_some_and(|j| j.0.none)
    }

    /// `path` with the new arcs that its job keeps for it, where it keeps some.
    #[must_use]
    pub fn to_come(self, path: &Toolpath) -> Option<Toolpath> {
        self.job.and_then(|job| job.put(path))
    }

    /// No cut of `path` gets new arcs in its job: a plan with the same lines says so.
    pub fn leave_out(self, path: &Toolpath) {
        if let Some(job) = self.job {
            job.keep(path, &[]);
        }
    }

    /// `path` for the caller of the generator, where `swaps` are its new arcs, none where
    /// they do not pass: with them at once, or with its lines where a job keeps them.
    pub(super) fn or_kept(self, path: Toolpath, swaps: &[Swap]) -> Toolpath {
        match self.job {
            Some(job) => job.keep(&path, swaps),
            None if swaps.is_empty() => {}
            None => return splice(&path, swaps),
        }
        path
    }
}

impl NewArcs {
    /// A run with no new arc.
    #[must_use]
    pub fn none() -> Self {
        Self(Arc::new(Run { none: true, ..Run::default() }))
    }

    /// `spec` for the plans of this run.
    #[must_use]
    pub fn beside<'a>(&'a self, spec: &'a AvoidSpec) -> Beside<'a> {
        Beside { spec, job: Some(self) }
    }

    /// Whether [`Self::given`] put a new arc into a path.
    #[must_use]
    pub fn any(&self) -> bool {
        self.0.given.load(Ordering::Relaxed)
    }

    /// Keep what the plan of `path` says of each of its cuts, also that it has no new arc.
    fn keep(&self, path: &Toolpath, swaps: &[Swap]) {
        let mut cuts = self.0.cuts.lock().unwrap_or_else(PoisonError::into_inner);
        each_cut(path, |at, lines| {
            let here = swaps.iter().filter(|s| s.at >= at && s.end <= at + lines.len());
            let arcs: Vec<Swap> = here.map(|s| Swap { at: s.at - at, end: s.end - at, arc: s.arc }).collect();
            if !cuts.iter().any(|(of, known)| *known == arcs && of == lines) {
                cuts.push((lines.to_vec(), arcs));
            }
        });
    }

    /// `path` with the kept arcs, in each cut that has the lines they were made for. The
    /// plans of a job come in any order, and one chain can be planned again. So a cut
    /// gets arcs only where each plan with its lines says the same arcs.
    #[must_use]
    pub fn given(&self, path: Toolpath) -> Toolpath {
        let Some(arcs) = self.put(&path) else { return path };
        self.0.given.store(true, Ordering::Relaxed);
        arcs
    }

    /// [`Self::given`], or `None` where `path` gets no arc.
    fn put(&self, path: &Toolpath) -> Option<Toolpath> {
        let mut swaps = Vec::new();
        let cuts = self.0.cuts.lock().unwrap_or_else(PoisonError::into_inner);
        each_cut(path, |at, lines| {
            let mut known = cuts.iter().filter(|(of, _)| of == lines).map(|(_, arcs)| arcs);
            if let (Some(arcs), None) = (known.next(), known.next()) {
                swaps.extend(arcs.iter().map(|s| Swap { at: s.at + at, end: s.end + at, arc: s.arc }));
            }
        });
        (!swaps.is_empty()).then(|| splice(path, &swaps))
    }
}

/// Call `read` with each cut of `path`: where it starts, and its lines.
fn each_cut(path: &Toolpath, mut read: impl FnMut(usize, &[Move])) {
    let mut at = 0;
    while at < path.moves.len() {
        let end = cut_end(path, at);
        if end > at {
            read(at, &path.moves[at..end]);
        }
        at = end.max(at + 1);
    }
}

#[cfg(test)]
#[path = "contour_new_arcs_tests.rs"]
mod tests;
