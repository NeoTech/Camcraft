//! #9276: the path of `main` beside a path with ring arcs put back to
//! lines, for each step after the emitter.
//!
//! `ring_arc_main::or_main` chooses between the two paths at the end of
//! the emitter. A step after it can still tell lines from arcs. Found by
//! our own check, when `offset_picks::held` still ran after the emitter: it
//! looked for the arc of an Arc entry on the finished path, took the first
//! arc of the ring for it on `main`, found a line there, and refused a start
//! point that `main` holds. That check is in the emitter now (#3325), so
//! `or_main` covers it.
//!
//! So the choice is not over until the last reader has read the path:
//!
//! - a step of a planner runs under [`then`], on both paths. Where the
//!   two results are not the same path but for the lines, with the same
//!   notes, the result of `main` is the answer, its refusal included;
//! - the application asks [`main_of`] for the path of `main` where it
//!   plans again from what it reads on a path (the stock in a box round
//!   it), so both plan the same levels;
//! - it runs a job under [`watched`], which says if a path with lines
//!   was given out. If the job then has a refusal or a finding, it runs
//!   again under [`with_main`], and `main` is the answer unless it has
//!   that finding too.
//!
//! The paths of `main` are kept while one of these runs, for the thread
//! that runs it, and only for the paths with lines.

use std::borrow::Cow;
use std::cell::RefCell;

use crate::cl::Toolpath;

use super::super::GenError;
use super::ring_arc_main::{Chords, moves_for_arcs, notes_but_fit};

/// The path of `main` for a path with the lines `lines` in it.
struct Twin {
    main: Toolpath,
    lines: Chords,
}

/// What is kept on one thread: by how many calls, whether the fit is the
/// one of `main` for all of them, and the paths, the last one last.
#[derive(Default)]
struct Kept {
    open: usize,
    main: bool,
    twins: Vec<Twin>,
}

thread_local! {
    static KEPT: RefCell<Kept> = RefCell::default();
}

/// One call that keeps the paths, and the fit before it. The first call
/// forgets the paths at its end, also where the work in it panics.
struct Keep(bool);

impl Keep {
    /// `main`: with the fit of `main` from here on.
    fn open(main: bool) -> Self {
        KEPT.with_borrow_mut(|k| {
            k.open += 1;
            let before = k.main;
            k.main |= main;
            Self(before)
        })
    }
}

impl Drop for Keep {
    fn drop(&mut self) {
        KEPT.with_borrow_mut(|k| {
            k.main = self.0;
            k.open = k.open.saturating_sub(1);
            if k.open == 0 {
                k.twins = Vec::new();
            }
        });
    }
}

impl Kept {
    /// Where the path of `main` for `path` is, the last one first. Two that
    /// fit are one plan made twice, so either would do.
    fn of(&self, path: &Toolpath) -> Option<usize> {
        self.twins.iter().rposition(|t| moves_for_arcs(path, &t.main, &t.lines))
    }
}

/// Whether each path is to be the one of `main` ([`with_main`]).
pub(super) fn main_only() -> bool {
    KEPT.with_borrow(|k| k.main)
}

/// `ours` where it is the path `main` but for `lines`; `main` is then
/// kept beside it. Everywhere else `main`, a refusal too.
pub(super) fn ours_or_main(ours: Result<Toolpath, GenError>, main: Result<Toolpath, GenError>, lines: Chords) -> Result<Toolpath, GenError> {
    match (ours, main) {
        (Ok(o), Ok(m)) if moves_for_arcs(&o, &m, &lines) && notes_but_fit(&o) == notes_but_fit(&m) => {
            KEPT.with_borrow_mut(|k| {
                if k.open > 0 {
                    k.twins.push(Twin { main: m, lines });
                }
            });
            Ok(o)
        }
        (_, main) => main,
    }
}

/// The step `step` on the path of `make`: on the path of `main` beside
/// it too, if it has one, and the choice between the two is made again.
pub(in super::super) fn then(
    make: impl FnOnce() -> Result<Toolpath, GenError>,
    step: impl Fn(Toolpath) -> Result<Toolpath, GenError>,
) -> Result<Toolpath, GenError> {
    let _keep = Keep::open(false);
    let path = make()?;
    let twin = KEPT.with_borrow_mut(|k| k.of(&path).map(|at| k.twins.remove(at)));
    let ours = step(path);
    match twin {
        Some(Twin { main, lines }) => ours_or_main(ours, step(main), lines),
        None => ours,
    }
}

/// The path of `main` for `path`: the one kept beside it where it has
/// lines in the place of ring arcs, and `path` itself everywhere else.
#[must_use]
pub fn main_of(path: &Toolpath) -> Cow<'_, Toolpath> {
    let twin = KEPT.with_borrow(|k| k.of(path).and_then(|at| k.twins.get(at)).map(|t| t.main.clone()));
    twin.map_or(Cow::Borrowed(path), Cow::Owned)
}

/// What `job` gives, and whether a path with lines in the place of ring
/// arcs was given out in it.
pub fn watched<T>(job: impl FnOnce() -> T) -> (T, bool) {
    let _keep = Keep::open(false);
    let made = job();
    (made, KEPT.with_borrow(|k| !k.twins.is_empty()))
}

/// What `job` gives with the ring arcs of `main`: none is read.
pub fn with_main<T>(job: impl FnOnce() -> T) -> T {
    let _keep = Keep::open(true);
    job()
}
