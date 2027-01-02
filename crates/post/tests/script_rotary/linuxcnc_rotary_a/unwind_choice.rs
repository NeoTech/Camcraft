//! Which turn the unwind inside an operation takes: nearest the middle of
//! the travel, at most ten turns past the fewest that fit, on either side.
//! And what the post says where it cannot unwind.
//!
//! Provenance: original record streams over our own machine files and
//! post. No vendor material.
//!
//! Gate map (M4.4): covers assets/posts/linuxcnc.cps,
//! assets/machines/linuxcnc-4axis.mch, camcraft_post::post::engine,
//! camcraft_post::post::rotary_run.

use super::refusals::refused;
use super::unwind::{cuts, rings, travel, unwinds};
use super::{on, post, section};
use camcraft_post::cl::MoveKind;
use camcraft_post::post::cnc;

/// One ring that turns away from a travel that ends at the index. A goes to
/// the middle of the travel, also when that middle is far from 0, and on a
/// very wide travel it stops ten turns past the one turn that would do.
/// The same on a travel below the index as on one above it.
#[test]
fn the_unwind_goes_to_the_middle_of_the_travel_and_no_more_than_ten_turns_past_the_fewest() {
    for (lo, hi, way, word) in
        [(0.0, 1800.0, -1.0, "A1080"), (0.0, 99999.0, -1.0, "A3960"), (-1800.0, 0.0, 1.0, "A-1080"), (-99999.0, 0.0, 1.0, "A-3960")]
    {
        let (wide, tight) = (post(&travel(-360000.0, 360000.0), &rings(1, way, true)), post(&travel(lo, hi), &rings(1, way, true)));
        assert!(tight.warnings.is_empty(), "{lo}..{hi}: {:?}", tight.warnings);
        assert_eq!(cuts(&wide.program).0, cuts(&tight.program).0, "{lo}..{hi}");
        assert_eq!(unwinds(&tight.program, "G53 G0 Z0"), 1, "{}", tight.program);
        assert!(tight.program.lines().any(|l| l.split_whitespace().eq(["G0", word])), "{lo}..{hi}: {}", tight.program);
    }
}

/// A rapid that turns A inside the travel, then a ring that does not fit
/// from there: the unwind stands at the end of that rapid.
#[test]
fn a_run_after_a_rapid_that_turns_a_is_unwound_at_the_end_of_that_rapid() {
    let mut moves = vec![on(MoveKind::Rapid, 0.0, 30.0, 0.0), on(MoveKind::Rapid, 0.0, 30.0, 90.0), on(MoveKind::Feed, 0.0, 10.0, 90.0)];
    moves.extend((1..=36).map(|k| on(MoveKind::Feed, 0.0, 10.0, 90.0 - 10.0 * f64::from(k))));
    let stream = cnc::serialize(&section("Rings", moves));
    let (wide, tight) = (post(&travel(-360000.0, 360000.0), &stream), post(&travel(0.0, 450.0), &stream));
    assert!(wide.warnings.is_empty() && tight.warnings.is_empty(), "{:?} {:?}", wide.warnings, tight.warnings);
    assert_eq!(cuts(&wide.program).0, cuts(&tight.program).0);
    assert_eq!(unwinds(&tight.program, "G53 G0 Z0"), 1, "{}", tight.program);
    assert!(tight.program.lines().any(|l| l.split_whitespace().eq(["G0", "A450"])), "{}", tight.program);
}

/// A ring with no rapid before it cannot be unwound: the refusal names the
/// angle and the travel, and says that the post found no rapid to unwind at.
#[test]
fn a_run_with_no_rapid_before_it_is_refused_in_words_that_say_so() {
    let mut moves = vec![on(MoveKind::Feed, 0.0, 10.0, 0.0)];
    moves.extend((1..=36).map(|k| on(MoveKind::Feed, 0.0, 10.0, -10.0 * f64::from(k))));
    let out = post(&travel(0.0, 360.0), &cnc::serialize(&section("Rings", moves)));
    refused(&out, "is beyond the A axis travel 0..360 degrees");
    refused(&out, "the post found no rapid before this move where whole turns taken off A at the safe Z keep the cut inside the travel");
}
