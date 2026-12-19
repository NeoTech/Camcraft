//! THE one walk at the machine check, on a narrow B stroke (#5013):
//! the check judges the walk's resolved letters, never a canonical
//! re-derivation of the tool axis. Pins mutation M2 of the review of
//! 1ef26d960 (`machine/check.rs`: `axis_to_angles(a)` in place of
//! `step.to`), which the AOuter and roomy-B pins of `one_walk_letters`
//! let pass.
//!
//! Provenance: RS-274 modal rotary words; the branch law is
//! `cl::pose`'s own. Gate map: covers the machine check
//! (`pose_problems` on the resolved letters) and `post::dump`.

use camcraft_post::cl::{RotaryTravel, Toolpath};
use camcraft_post::machine::{MachineCheck, parse_mch};

use super::one_walk_letters::{axis, close, dump_of, feed, head, letters_of};

#[test]
fn the_check_judges_the_walks_branch_on_a_narrow_b_stroke() {
    // The review of 1ef26d960 (mutation M2): on a Letters nest (the
    // joints ARE the letters) with B -120..120, the lean whose
    // canonical pair A85 B-175 sits outside the B stroke resolves to
    // the in-stroke near branch A95 B5. The record commands A95 B5 and
    // the check passes it, because it judges the walk's letters; a
    // check that re-derived the canonical pair from the axis would
    // refuse B-175 here.
    let travel = RotaryTravel {
        a: Some((-180.0, 180.0)),
        b: Some((-120.0, 120.0)),
    };
    let t = Toolpath::new(vec![
        feed([0.0, 0.0, 20.0], [0.0, 0.0, 22.0], Some(axis(80.0, -10.0))),
        feed([0.0, 0.0, 22.0], [0.0, 0.0, 24.0], Some(axis(85.0, -175.0))),
    ]);
    let read = letters_of(&dump_of(&t, "NarrowB", travel));
    assert_eq!(read.len(), 2, "{read:?}");
    assert!(close(read[0], [80.0, -10.0, 0.0]), "the first lean: {:?}", read[0]);
    assert!(
        close(read[1], [95.0, 5.0, 0.0]),
        "the in-stroke near branch, never the canonical B-175: {:?}",
        read[1]
    );
    let m =
        parse_mch(&head((-180.0, 180.0), (-120.0, 120.0)).to_string()).expect("the machine parses");
    let mut check = MachineCheck::default();
    check.check_path(&m, None, &t, [0.0; 3], [false; 3], true);
    assert!(
        check.problems.is_empty(),
        "the check judges the walk's A95 B5, not the canonical B-175: {:?}",
        check.problems
    );
}
