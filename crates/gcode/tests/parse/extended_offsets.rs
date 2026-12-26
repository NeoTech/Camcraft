//! Extended work offsets (#9044): `G154 P<n>` on a Haas and `G54.1 P<n>` on a FANUC select an offset with its own origin.
//! Provenance: the Haas mill G-code list (G154 P1 to P99), RS-274/NGC (NISTIR 6556) for the frame rule; programs made up, values by hand.

use camcraft_gcode::{CutterRadii, Dialect, ExtendedOffsets, GcodeError, ParseOptions, ParsedProgram, ReferencePositions, WorkOffset};
use camcraft_geometry::geometry::Point3;

use crate::parse_in_time;

fn read(dialect: Dialect, origins: &[(WorkOffset, Point3)], nc: &str) -> Result<ParsedProgram, GcodeError> {
    let mut references = ReferencePositions::default();
    for (offset, at) in origins {
        references.set_origin(*offset, *at);
    }
    parse_in_time(nc, &ParseOptions { dialect, references, ..Default::default() })
}

fn ok(dialect: Dialect, origins: &[(WorkOffset, Point3)], nc: &str) -> ParsedProgram {
    match read(dialect, origins, nc) {
        Ok(p) => p,
        Err(e) => panic!("refused {nc:?}: {e:?}"),
    }
}

const P2: Point3 = Point3 { x: 100.0, y: 0.0, z: -10.0 };

#[test]
fn an_extended_offset_is_read_beside_a_move_and_has_its_own_origin() {
    for (d, block, offset) in [
        (Dialect::haas(), "G0 G90 G154 P2 X5. Y6. Z7.", WorkOffset::G154(2)),
        (Dialect::fanuc(), "G0 G90 G54.1 P2 X5. Y6. Z7.", WorkOffset::G54p1(2)),
    ] {
        let p = ok(d, &[(offset, P2), (WorkOffset::G55, Point3::ZERO)], &format!("G21\n{block}\nM30\n"));
        let s = &p.sections[0];
        assert_eq!((s.work_offset, s.work_origin), (offset, Some(P2)), "{block}");
        assert_eq!(s.toolpath.moves[0].to, Point3::new(5.0, 6.0, 7.0), "{block}");
    }
}

#[test]
fn a_change_after_motion_moves_the_cursor_by_the_two_origins() {
    let origins = [(WorkOffset::G54, Point3::ZERO), (WorkOffset::G154(2), P2)];
    let p = ok(Dialect::haas(), &origins, "G21 G90 G54\nG0 X10. Y0 Z5.\nG154 P2\nG0 X1.\nG54 X0\nM30\n");
    // Machine X10 Z5 is X-90 Z15 in G154 P2.
    let m = p.sections[1].toolpath.moves[0];
    assert_eq!((m.from, m.to), (Point3::new(-90.0, 0.0, 15.0), Point3::new(1.0, 0.0, 15.0)));
    // Back in G54: machine X101 Z5.
    assert_eq!(p.sections[2].toolpath.moves[0].from, Point3::new(101.0, 0.0, 5.0));
}

#[test]
fn an_unknown_origin_is_refused_by_the_word_of_the_control() {
    let e = read(Dialect::haas(), &[(WorkOffset::G54, Point3::ZERO)], "G21 G90\nG0 X1. Y0 Z5.\nG154 P2\nM30\n");
    assert!(
        matches!(&e, Err(GcodeError::MissingReferencePosition { line: 3, code }) if code == "G154 P2 after motion in G54"),
        "{e:?}"
    );
    let e = read(Dialect::fanuc(), &[], "G21 G90 G54.1 P7\nG53 G0 Z0\n");
    assert!(matches!(&e, Err(GcodeError::MissingReferencePosition { line: 2, code }) if code == "G53 in G54.1 P7"), "{e:?}");
}

#[test]
fn two_extended_offsets_are_two_sections_and_two_origins() {
    let origins = [(WorkOffset::G154(1), Point3::ZERO), (WorkOffset::G154(2), P2)];
    let p = ok(Dialect::haas(), &origins, "G21 G90 G154 P1\nG0 X0 Y0 Z5.\nG154 P2 X0\nM30\n");
    let got: Vec<_> = p.sections.iter().map(|s| (s.work_offset, s.work_origin)).collect();
    assert_eq!(got, vec![(WorkOffset::G154(1), Some(Point3::ZERO)), (WorkOffset::G154(2), Some(P2))]);
}

#[test]
fn a_g10_l2_does_not_write_an_extended_offset() {
    let origins = [(WorkOffset::G154(3), P2)];
    let p = ok(Dialect::haas(), &origins, "G21 G90\nG10 L2 P3 X1. Y2. Z3.\nG154 P3\nG0 X5. Y0 Z0\nM30\n");
    assert_eq!(p.sections[0].work_origin, Some(P2));
}

#[test]
fn a_bad_p_word_is_refused_by_name_and_line() {
    for (d, block) in [
        (Dialect::haas(), "G154 P0"),
        (Dialect::haas(), "G154 P100"),
        (Dialect::haas(), "G154 P1.5"),
        (Dialect::haas(), "G154 P-1"),
        (Dialect::fanuc(), "G54.1 P301"),
        (Dialect::fanuc(), "G54.1 P65537"),
    ] {
        let e = read(d, &[], &format!("G21\n{block}\n"));
        assert!(matches!(&e, Err(GcodeError::UnsupportedCode { line: 2, code, .. }) if code == block), "{block}: {e:?}");
    }
    for (d, block, says) in [
        (Dialect::haas(), "G154", "G154 needs a P word (P1 to P99)"),
        (Dialect::fanuc(), "G54.1 X5.", "G54.1 needs a P word (P1 to P300)"),
        (Dialect::haas(), "G4 G154 P1", "two meanings"),
        (Dialect::haas(), "G10 L2 G154 P1 X0", "two meanings"),
        (Dialect::haas(), "G64 G154 P1", "two meanings"),
        (Dialect::haas(), "G82 G154 P1 X0 Y0 Z-1. R1. F100.", "two meanings"),
        (Dialect::haas(), "G54 G154 P1", "Group 12"),
    ] {
        let e = read(d, &[], &format!("G21\n{block}\n"));
        assert!(matches!(&e, Err(GcodeError::InvalidModal { line: 2, message }) if message.contains(says)), "{block}: {e:?}");
    }
    ok(Dialect::haas(), &[], "G154 P99\n");
    ok(Dialect::fanuc(), &[], "G54.1 P300\n");
}

#[test]
fn a_control_without_the_word_refuses_it() {
    for (d, block) in [
        (Dialect::fanuc(), "G154 P1"),
        (Dialect::haas(), "G54.1 P1"),
        (Dialect::linuxcnc(), "G54.1 P1"),
        (Dialect::rs274(), "G154 P1"),
    ] {
        let e = read(d.clone(), &[], &format!("G21\n{block}\n"));
        assert!(matches!(e, Err(GcodeError::UnsupportedCode { line: 2, .. })), "{}: {block}: {e:?}", d.name);
    }
}

#[test]
fn each_offset_prints_and_reads_the_word_of_its_control() {
    for (offset, word, number) in [
        (WorkOffset::G54, "G54", 1),
        (WorkOffset::G59, "G59", 6),
        (WorkOffset::G154(1), "G154 P1", 7),
        (WorkOffset::G154(99), "G154 P99", 105),
        (WorkOffset::G54p1(300), "G54.1 P300", 306),
    ] {
        assert_eq!((offset.to_string().as_str(), offset.number()), (word, number));
        assert_eq!(offset.index() + 1, usize::from(number));
        assert_eq!(WorkOffset::from_word(word), Some(offset));
        assert_eq!(WorkOffset::from_word(&word.replace(' ', "").to_lowercase()), Some(offset));
    }
    for bad in ["", "G53", "G60", "G154", "G154 P", "G154 P0", "G154 P100", "G54.1 P301", "G55 P1", "P1"] {
        assert_eq!(WorkOffset::from_word(bad), None, "{bad:?}");
    }
    assert!(ExtendedOffsets::G154.has(WorkOffset::G154(4)) && ExtendedOffsets::None.has(WorkOffset::G59));
    assert!(!ExtendedOffsets::G54p1.has(WorkOffset::G154(4)) && !ExtendedOffsets::None.has(WorkOffset::G154(4)));
}

#[test]
fn an_origin_out_of_range_is_refused_by_the_name_of_its_offset() {
    let e = read(Dialect::haas(), &[(WorkOffset::G154(4), Point3::new(f64::NAN, 0.0, 0.0))], "G21\n");
    assert!(matches!(&e, Err(GcodeError::InvalidOptions { field, .. }) if field.contains("G154 P4")), "{e:?}");
}

#[test]
fn the_p_of_an_offset_does_not_change_the_dwell_of_an_active_cycle() {
    let origins = [(WorkOffset::G54, Point3::ZERO), (WorkOffset::G154(2), Point3::ZERO)];
    let nc = "G21 G90 G54 G0 X0 Y0 Z5.\nG82 X1. Y0 Z-1. R1. P500 F100.\nG154 P2 X10.\nG154 P2\nG80\nM30\n";
    let p = ok(Dialect::haas(), &origins, nc);
    let holes: Vec<_> = p.sections.iter().flat_map(|s| &s.toolpath.cycles).map(|c| (c.xy.x, c.dwell)).collect();
    assert_eq!(holes, [(1.0, 0.5), (10.0, 0.5)], "the offset alone drills no hole");
}

#[test]
fn an_offset_change_is_refused_while_a_compensation_holds() {
    let mut references = ReferencePositions::default();
    for offset in [WorkOffset::G54, WorkOffset::G55, WorkOffset::G154(2)] {
        references.set_origin(offset, Point3::ZERO);
    }
    let cutter_radii = CutterRadii { d_registers: vec![(1, 2.0)], tool_radii: Vec::new() };
    let options = ParseOptions { dialect: Dialect::haas(), references, cutter_radii, ..Default::default() };
    for word in ["G55", "G154 P2"] {
        // The move of line 3 is held for the span, so the change comes while compensation is active.
        let nc = format!("G21 G90 G54 G0 X0 Y0 Z5.\nG41 D1\nG1 X10. F100.\n{word}\nM30\n");
        let e = parse_in_time(&nc, &options).expect_err(word);
        assert!(matches!(&e, GcodeError::CutterComp { line: 4, .. }) && e.to_string().contains("work offset change"), "{word}: {e:?}");
    }
}

#[test]
fn a_passive_m_code_can_own_the_p_word_too() {
    let options = ParseOptions { dialect: Dialect::haas(), passive_m: vec![19], ..Default::default() };
    for block in ["G154 M19 P90", "M19 G154 P2"] {
        let e = parse_in_time(&format!("G21\n{block}\n"), &options);
        assert!(matches!(&e, Err(GcodeError::InvalidModal { line: 2, message }) if message.contains("two meanings")), "{block}: {e:?}");
    }
    parse_in_time("G21\nM19\nG154 P2\n", &options).expect("each on its own block");
}
