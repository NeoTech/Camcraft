//! The refusal of a V2 Trochoidal Slot that has no path at any forward step
//! (review of #8936): it speaks of the steps that were tried, not of a passage
//! that is too narrow, and no step past the bound of the strokes is tried.
//! Provenance: our own tests.

use super::super::tests::params;
use super::super::{MAX_STROKES, trochoid_v2};
use crate::geo2d::Point2;
use crate::machining2d::trochoid_slot::{TrochoidParams, TrochoidReturn};

/// A slot of 9 mm for a tool of 8 mm, `len` long, at a typed `step`.
fn narrow(len: f64, step: f64) -> Result<(), String> {
    let p = TrochoidParams { tool_diameter: 8.0, ret: TrochoidReturn::Retract, ..params(9.0, step) };
    trochoid_v2(Point2::new(5.0, 3.0), Point2::new(5.0 + len, 3.0), &p).map(|_| ()).map_err(|e| e.to_string())
}

#[test]
fn a_slot_without_a_turn_back_names_the_steps_and_not_the_width() {
    std::thread::scope(|s| {
        for (len, step) in [(20.0, 1.0), (40.0, 0.635)] {
            s.spawn(move || {
                let e = narrow(len, step).expect_err("no turn-back at these steps");
                assert!(!e.contains("narrower"), "{e}");
                let tried = e.split_once("were tried, ").and_then(|(_, t)| t.split_once(" mm: the first one has no turn-back; a different step can have a path")).expect(&e).0;
                let (first, last) = tried.split_once(" mm down to ").expect(tried);
                assert_eq!(first, format!("{step:.3}"));
                let last: f64 = last.parse().expect("the last step");
                // 9 mm less the tool: the strokes go 1 mm past the line. Half a
                // digit of the text is the room of the last step.
                assert!(last < 0.2 && (len + 1.0) / (last + 0.0005) <= MAX_STROKES, "{e}");
            });
        }
        // The step that the text speaks of: the same slot has a path at it.
        s.spawn(|| narrow(20.0, 0.4).expect("a different step has a turn-back"));
    });
}
