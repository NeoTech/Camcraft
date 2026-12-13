//! The `brother-a00.cps` script suite (#926 layout): the post binary on
//! every recorded edge-case stream (`recorded/streams/*.cnc`), its program or
//! its named refusal compared with the golden in `recorded/golden/brother-a00/`.
//! No app, no toolpath generation: the inputs are recorded, and their
//! generators keep them current (`recorded_streams.rs`, app's
//! `recorded_post_streams.rs`).
//!
//! Regenerate after an intentional change, then read the diff:
//! `WRITE_GOLDEN=1 cargo test -p camcraft-post --test script_goldens script_brother_a00::`
//!
//! The dialect this locks: no G20/G21 unit word and no G17/G18/G19 plane
//! word (the A00 has neither), G77 synchro tapping with I/J plus the
//! M241-M250 tap time constant, G100 for the tool change, G54-G59 and
//! G54.1 P1-P48, G10 L2 for a probe result, and a named refusal for
//! everything the machine does not have (a rotary move, an XZ/YZ arc, a
//! floating tap holder, a unit that disagrees with the machine).
//!
//! Gate map (M4.4): covers assets/posts/brother-a00.cps,
//! camcraft_post::post::engine, camcraft_post::post::cnc, the post binary.

use crate::recorded;

post_suite!("brother-a00.cps");

/// The holes of a pattern handed over back to back: one cycle block carries them
/// all, with a bare `X… Y…` per further hole and the third hole's depth re-stated
/// (manual 5.3.4: a block inside the group machines the hole it names). The seat
/// puts the tool on the section's retract plane before the cycle takes effect, so
/// `G98` returns every hole there - the program never crosses at the R plane.
#[test]
fn drill_pattern() {
    crate::recorded::check("brother-a00.cps", "drill_pattern");
}
