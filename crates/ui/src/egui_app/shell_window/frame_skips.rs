//! #8410: a frame that is not drawn says so - in the log with its reason, and
//! in a toast for as long as frames fail, so that the user can send both. An occluded or
//! outdated surface is the normal course of a window (minimised, resized): it
//! goes to the log only.
//!
//! Provenance: our own rate limit; the reasons are the surface states of wgpu.

use std::time::Duration;

use camcraft_app::clock::Instant;

use crate::state::State;

/// The same reason again is logged after this long, with its count.
const QUIET: Duration = Duration::from_secs(10);
/// The line is written again after this long of failing frames: a
/// message goes away from the screen after 6 s (early read 8298690070).
const REPEAT: Duration = Duration::from_secs(3);

/// The line of a fault, with `{reason}` still to fill.
const NOTICE: &str = "The window could not draw a frame ({reason}). Please send the log file with a problem report.";

/// The line of a fault with this reason.
pub(in crate::egui_app) fn notice(reason: &str) -> String {
    camcraft_i18n::tr(NOTICE).replace("{reason}", &camcraft_i18n::tr(reason))
}

/// Put the line in the fault's own toast. It never writes over the status, so
/// a standing warning stays (decision 8304684962); the toast starts its life
/// again at each write.
pub(in crate::egui_app) fn say(state: &mut State, line: String) {
    state.frame_fault.text = line;
    state.frame_fault.writes = state.frame_fault.writes.wrapping_add(1);
}

/// The line of the last frame fault and the count of its writes, for its
/// toast. Empty until a frame fails.
#[derive(Default)]
pub(crate) struct FrameFault {
    pub(in crate::egui_app) text: String,
    pub(in crate::egui_app) writes: u64,
}

/// Why a frame was not drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Skip {
    Timeout,
    Validation,
    Lost,
    Outdated,
    Occluded,
}

impl Skip {
    fn words(self) -> &'static str {
        match self {
            Skip::Timeout => "the surface timed out",
            Skip::Validation => "a validation error",
            Skip::Lost => "the surface was lost",
            Skip::Outdated => "the surface was outdated",
            Skip::Occluded => "the window was covered",
        }
    }

    /// A fault of the graphics path, not the normal course of a window.
    fn is_fault(self) -> bool {
        matches!(self, Skip::Timeout | Skip::Validation | Skip::Lost)
    }
}

/// What a skipped frame has to say.
#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct Said {
    pub log: Option<String>,
    pub status: Option<String>,
}

/// The skipped frames so far.
#[derive(Default)]
pub(super) struct FrameSkips {
    /// Each reason with the time of its last log line and the frames since.
    seen: Vec<(Skip, Instant, u64)>,
    told_user: Option<Instant>,
}

impl FrameSkips {
    pub(super) fn note(&mut self, skip: Skip, now: Instant) -> Said {
        let log = match self.seen.iter_mut().find(|s| s.0 == skip) {
            Some((_, last, count)) => {
                *count = count.saturating_add(1);
                (now.saturating_duration_since(*last) >= QUIET).then(|| {
                    *last = now;
                    let more = std::mem::take(count);
                    format!("gpu: frame not drawn: {} ({more} times since the last line)", skip.words())
                })
            }
            None => {
                self.seen.push((skip, now, 0));
                Some(format!("gpu: frame not drawn: {}", skip.words()))
            }
        };
        let due = self.told_user.is_none_or(|at| now.saturating_duration_since(at) >= REPEAT);
        let status = (skip.is_fault() && due).then(|| {
            self.told_user = Some(now);
            notice(skip.words())
        });
        Said { log, status }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fault_is_logged_with_its_reason_and_stays_in_the_status_bar() {
        let (mut s, t) = (FrameSkips::default(), Instant::now());
        let first = s.note(Skip::Validation, t);
        assert_eq!(first.log.as_deref(), Some("gpu: frame not drawn: a validation error"));
        assert!(first.status.is_some_and(|l| l.contains("a validation error")));
        assert_eq!(s.note(Skip::Validation, t), Said::default(), "the same reason at once is quiet");
        let later = s.note(Skip::Validation, t + QUIET);
        assert_eq!(later.log.as_deref(), Some("gpu: frame not drawn: a validation error (2 times since the last line)"));
        assert!(later.status.is_some());
        assert_eq!(s.note(Skip::Validation, t + QUIET + REPEAT / 2).status, None, "not on each frame");
        assert!(s.note(Skip::Validation, t + QUIET + REPEAT).status.is_some(), "again before the message goes away");
        assert!(s.note(Skip::Lost, t + QUIET).log.is_some(), "a new reason is logged at once");
    }

    #[test]
    fn a_covered_or_outdated_window_is_no_fault() {
        let (mut s, t) = (FrameSkips::default(), Instant::now());
        for skip in [Skip::Occluded, Skip::Outdated] {
            let said = s.note(skip, t);
            assert!(said.log.is_some() && said.status.is_none(), "{skip:?}");
        }
        assert!(s.note(Skip::Timeout, t).status.is_some(), "a later fault still reaches the user");
    }
}
