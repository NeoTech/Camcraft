//! #9060: the reader marks each Z that `G28`, `G30` or `G53` gave. The
//! length compensation does not act on these codes, so such a Z is a place
//! of the spindle nose and not of the tip.
//!
//! Provenance: RS-274/NGC (NISTIR 6556) for the codes; our own programs.

use camcraft_gcode::{parse_with, CutterRadii, Dialect, ParseOptions, ReferencePositions};
use camcraft_geometry::geometry::Point3;

/// The NC line, the end Z and the two marks of each move of `body`.
fn marks(body: &str) -> Vec<(usize, f64, [bool; 2])> {
    let references = ReferencePositions { g28: Some(Point3::ZERO), g30: Some(Point3::ZERO), g53_origin: Some(Point3::new(0.0, 0.0, -500.0)), ..Default::default() };
    let cutter_radii = CutterRadii { tool_radii: vec![(1, 5.0)], ..Default::default() };
    let options = ParseOptions { dialect: Dialect::fanuc(), references, cutter_radii, ..Default::default() };
    let p = parse_with(&format!("G21 G90 G17 G54 T1 M6\n{body}"), &options).expect("the program is read");
    for s in &p.sections {
        assert_eq!((s.toolpath.moves.len(), s.move_lines.len()), (s.machine_z.len(), s.machine_z.len()), "one mark for each move");
    }
    p.sections.iter().flat_map(|s| s.move_lines.iter().zip(&s.toolpath.moves).zip(&s.machine_z).map(|((l, m), z)| (*l, m.to.z, *z))).collect()
}

const TIP: [bool; 2] = [false, false];
const UP: [bool; 2] = [false, true];
const THERE: [bool; 2] = [true, true];
const DOWN: [bool; 2] = [true, false];

#[test]
fn a_reference_z_is_marked_until_an_absolute_z_word() {
    let at = marks("G0 X1. Y1. Z10.\nG53 G0 Z0.\nG0 X5.\nG0 Z10.\nG0 X1.\n");
    assert_eq!(at, [(2, 10.0, TIP), (3, 500.0, UP), (4, 500.0, THERE), (5, 10.0, DOWN), (6, 10.0, TIP)]);
    // An increment from there stays, and the mark goes on over a tool change.
    let at = marks("G0 X1. Y1. Z10.\nG91 G28 Z0.\nG0 Z-20.\nT2 M6\nG0 X5.\nG90 G0 Z10.\n");
    assert_eq!(at, [(2, 10.0, TIP), (3, 500.0, UP), (4, 480.0, THERE), (6, 480.0, THERE), (7, 10.0, DOWN)]);
}

#[test]
fn only_the_z_of_a_reference_move_is_marked() {
    assert_eq!(marks("G0 X1. Y1. Z10.\nG53 G0 X0.\n")[1], (3, 10.0, TIP));
    assert_eq!(marks("G0 X1. Y1. Z10.\nG28 X0.\n").last(), Some(&(3, 10.0, TIP)));
    // The intermediate point is a tip; a G28 with no axis word sends all axes.
    assert_eq!(marks("G0 X1. Y1. Z10.\nG28 Z50.\n")[1..], [(3, 50.0, TIP), (3, 500.0, UP)]);
    assert_eq!(marks("G0 X1. Y1. Z10.\nG30\n")[1], (3, 500.0, UP));
}

#[test]
fn a_cycle_that_starts_at_home_goes_back_to_it() {
    let at = marks("G0 X1. Y1. Z10.\nG53 G0 Z0.\nG98 G81 X5. Z-5. R2. F100.\nX9.\nG80\nG0 X0.\n");
    let want = [(4, 500.0, THERE), (4, 2.0, DOWN), (4, -5.0, TIP), (4, 500.0, UP), (5, 500.0, THERE), (5, 2.0, DOWN), (5, -5.0, TIP), (5, 500.0, UP), (7, 500.0, THERE)];
    assert_eq!(at[2..], want);
    // A cycle that starts at a tip goes back to a tip.
    assert!(marks("G0 X1. Y1. Z10.\nG98 G81 X5. Z-5. R2. F100.\nG80\nG0 X0.\n").iter().all(|(.., m)| *m == TIP));
    // With G99 it stays at the R level, a tip.
    assert_eq!(marks("G0 X1. Y1. Z10.\nG53 G0 Z0.\nG99 G81 X5. Z-5. R2. F100.\nG80\nG0 X0.\n").last(), Some(&(6, 2.0, TIP)));
}

#[test]
fn a_compensated_span_that_starts_at_home_is_marked_up_to_its_z_word() {
    let at = marks("G0 X1. Y1. Z10.\nG53 G0 Z0.\nG1 F500. G41 X20. Y0.\nG1 Z-2.\nG1 X60.\nG40 G1 X80. Y-20.\nG0 X0.\n");
    assert!(at[2..].iter().all(|(_, z, m)| m[1] == (*z == 500.0)), "{at:?}");
    assert!(at.iter().any(|(l, _, m)| *l == 4 && *m == THERE) && at.last() == Some(&(8, -2.0, TIP)), "{at:?}");
}
