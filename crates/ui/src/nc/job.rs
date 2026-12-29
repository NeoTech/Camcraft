//! #2221 NC preparation. Provenance: CamCraft's #7054 document copy and
//! post worker. The live world and all display objects stay in the window.
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::thread::JoinHandle;

use camcraft_app::document_copy::{DocumentPrint, Staged};
use camcraft_app::nc_sim::playback;
use camcraft_app::stock_view::DEFAULT_TEXELS;

use super::{Setup, State};

enum Output {
    Built(DocumentPrint, Box<Result<playback::Playback, String>>),
    InWindow(String),
}

struct Pending {
    draft: Setup,
    rx: Receiver<Output>,
    thread: JoinHandle<()>,
}

#[derive(Default)]
pub(crate) struct Job {
    pending: Option<Pending>,
    // On cancel there is no publication, even if the answer is already queued.
    // Retain the handle to bound concurrent work on this document.
    ending: Option<JoinHandle<()>>,
}

impl Job {
    pub(crate) fn busy(&self) -> bool {
        self.pending.is_some() || self.ending.is_some()
    }

    pub(crate) fn preparing(&self) -> bool {
        self.pending.is_some()
    }

    pub(crate) fn cancel(&mut self) {
        if let Some(p) = self.pending.take() {
            self.ending = Some(p.thread);
        }
    }
}

pub(super) fn start(state: &mut State, draft: Setup) {
    let Some(program) = draft.program.clone() else { return };
    let staged = match Staged::of(&state.world) {
        Ok(staged) => staged,
        Err(e) => return super::run_here(state, draft, Some(e.cause)),
    };
    let opts = draft.opts.clone();
    let (tx, rx) = mpsc::channel();
    let work = move || {
        let copy = staged.print().and_then(|print| staged.into_world().map(|copy| (print, copy)));
        let out = match copy {
            Ok((print, copy)) => {
                Output::Built(print, Box::new(copy.run(|w| playback::run(w, &program, &opts, DEFAULT_TEXELS))))
            }
            Err(e) => Output::InWindow(e.cause),
        };
        drop(tx.send(out));
    };
    match std::thread::Builder::new().name("nc-playback".into()).spawn(work) {
        Ok(thread) => {
            state.nc.job.pending = Some(Pending { draft, rx, thread });
            *state.status = "Preparing NC playback…".into();
        }
        Err(e) => super::run_here(state, draft, Some(format!("worker could not start: {e}"))),
    }
}

/// Never wait in a frame. A document switch parks the receiver with its tab.
pub(crate) fn poll(state: &mut State) {
    if state.nc.job.ending.as_ref().is_some_and(JoinHandle::is_finished) {
        state.nc.job.ending = None;
    }
    let Some(pending) = state.nc.job.pending.as_ref() else { return };
    if !pending.draft.stamp.current(state) {
        state.nc.job.cancel();
        *state.status = super::STALE.into();
        return;
    }
    let output = pending.rx.try_recv();
    if matches!(output, Err(TryRecvError::Empty)) {
        return;
    }
    let Some(pending) = state.nc.job.pending.take() else { return };
    match output {
        Ok(Output::Built(print, result)) if print.still(&state.world) => super::publish(state, pending.draft, *result),
        Ok(Output::Built(..)) => *state.status = super::STALE.into(),
        Ok(Output::InWindow(why)) => super::run_here(state, pending.draft, Some(why)),
        Err(_) => super::publish(state, pending.draft, Err("NC playback worker stopped".into())),
    }
}
