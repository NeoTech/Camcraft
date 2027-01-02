//! #8410: the line of a frame fault stays on screen while frames fail, and for
//! a full status life after the last one (review 6588967207).
//!
//! Provenance: our own test over our own UI; no HSMWorks material.

use super::super::super::shell_window::frame_skips::notice;
use super::*;

/// The harness clock steps a quarter second a frame.
const SECOND: usize = 4;

#[test]
fn the_frame_fault_line_lasts_as_long_as_the_fault() {
    let mut h = shell_harness();
    h.run();
    let line = notice("the surface timed out");
    // A fault of 10 s, written each 3 s as the shell does.
    for step in 0..10 * SECOND {
        if step % (3 * SECOND) == 0 {
            *h.state_mut().state.status = line.clone();
        }
        h.run_steps(1);
        assert!(step < 2 || shows(&h, &line), "gone at step {step}");
    }
    // The last write was at 9 s: still there past its 6 s mark, gone later.
    h.run_steps(4 * SECOND);
    assert!(shows(&h, &line), "after a recovery the user still reads it");
    h.run_steps(past());
    assert!(!shows(&h, &line), "it is no sticky notice");
}
