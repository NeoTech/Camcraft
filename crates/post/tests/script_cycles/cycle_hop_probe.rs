//! The hop law after probing or cutting (#1028): a cycle that is read with no
//! rapid to its hole is seated at the section's own RetractPlane, or refused
//! by name. Split from `cycle_hop.rs` (the 400-line rule); the checker and
//! the post list are that module's.
//! Provenance: our own hop law (#994, #1028) over generic RS-274 canned-cycle
//! practice, no vendor material.
//! Gate map (M4.4): covers the cycle posts of `cycle_hop::CYCLE_POSTS`,
//! camcraft_post::post::engine, the post binary.

use super::cycle_hop::{assert_hop_law_from, check, check_from, post, CYCLE_POSTS};

/// #1028: a section whose first motion is probing - a protected descent
/// to Z5, a touch on the stock top at X10 Y10, a back-off to Z1 (below the
/// hop Z3) - and whose first cycle, at X30, is read straight after it with
/// no rapid to the hole; then a second hole by the stream's hop. With no
/// rapid in the section before the cycle, only the probe moves tell the
/// post where the tool stands.
const PROBE_THEN_CYCLE: &str = "; HSMW-CNC v1
PARAM StartX 10.000000
PARAM StartY 10.000000
PARAM StartZ 10.000000
PARAM OperationName ProbeThenPeck
PARAM ToolDiameter 6.000000
PARAM SpindleSpeed 1500.000000
PARAM WorkOffset G54
PARAM OriginX 0.000000
PARAM OriginY 0.000000
PARAM OriginZ 0.000000
PARAM ClearancePlane 10.000000
PARAM RetractPlane 3.000000
PARAM TopOfStock 0.000000
TOOL 3 DRILL-6
SECTION
GUARD 10000 10000 5000 F 300000
TOUCH 10000 10000 -5000 EXPECT 10000 10000 0 F 30000 M -
RETREAT 0 0 1000 EXPECT 10000 10000 1000 F 300000
CYCLE PECK X 30000 Y 10000 Z -8000 R 1000 ENTRY 0 Q 4000 P 0 F 60000 AT 0
Plunge X 30000 Y 10000 Z -3000 F 60000
Rapid X 30000 Y 10000 Z -2000
Plunge X 30000 Y 10000 Z -7000 F 60000
Rapid X 30000 Y 10000 Z -6000
Plunge X 30000 Y 10000 Z -8000 F 60000
Rapid X 30000 Y 10000 Z 1000
Rapid X 30000 Y 10000 Z 3000
Rapid X 50000 Y 10000 Z 3000
Rapid X 50000 Y 10000 Z 1000
CYCLE PECK X 50000 Y 10000 Z -8000 R 1000 ENTRY 0 Q 4000 P 0 F 60000 AT 9
Plunge X 50000 Y 10000 Z -3000 F 60000
Rapid X 50000 Y 10000 Z -2000
Plunge X 50000 Y 10000 Z -7000 F 60000
Rapid X 50000 Y 10000 Z -6000
Plunge X 50000 Y 10000 Z -8000 F 60000
Rapid X 50000 Y 10000 Z 1000
Rapid X 50000 Y 10000 Z 10000
ENDSECTION
";

#[test]
fn a_cycle_read_after_probing_or_cutting_is_seated_at_the_hop() {
    let checked = assert_hop_law_from(PROBE_THEN_CYCLE, "probe_then_cycle", true);
    // Mach3 and grblHAL refuse probe moves, so the probe case skips them.
    assert_eq!(checked.len(), CYCLE_POSTS.len() - 2, "{checked:?}");
    let probe = "GUARD 10000 10000 5000 F 300000\nTOUCH 10000 10000 -5000 EXPECT 10000 10000 0 F 30000 M -\nRETREAT 0 0 1000 EXPECT 10000 10000 1000 F 300000\n";
    for movement in ["Plunge X 10000 Y 10000 Z 1000 F 300000\n", "Arc CW X 10000 Y 10000 Z 1000 F 300000 I 20000 J 10000\n"] {
        let stream = PROBE_THEN_CYCLE.replace(probe, movement).replace("PARAM StartZ 10.000000", "PARAM StartZ 1.000000").replace(" AT 0\n", " AT 1\n").replace(" AT 9\n", " AT 10\n");
        assert_ne!(stream, PROBE_THEN_CYCLE);
        // A cut has no probe move: each cycle post is checked, Mach3 and
        // grblHAL included.
        let checked = assert_hop_law_from(&stream, "cut_then_cycle", true);
        assert_eq!(checked, CYCLE_POSTS, "cut_then_cycle must check each cycle post");
    }
}

#[test]
fn a_cycle_read_after_probing_without_a_hop_is_refused_by_name() {
    let stream = PROBE_THEN_CYCLE.replace("PARAM RetractPlane 3.000000\n", "");
    for script in CYCLE_POSTS {
        // These posts refuse probing before they can reach the cycle hop.
        if matches!(script, "mach3.cps" | "grblhal.cps") {
            continue;
        }
        match post(script, &stream, "probe_no_hop") {
            Ok(program) => panic!("{script}: a cycle after probing with no hop must be refused:\n{program}"),
            Err(e) => assert!(e.contains("no RetractPlane to traverse at"), "{script}: refused, but not by name: {e}"),
        }
    }
}

#[test]
fn the_checker_reads_probe_moves_and_incremental_back_offs() {
    // A G31 touch to Z0, a G91 back-off of 1 to Z1, then a cycle read
    // away from the touch: the control positions at Z1, below the hop.
    let bad = "G00 X10 Y10 Z10\nG31 X10 Y10 Z0 F30\nG91 G01 X0 Y0 Z1 F300\nG90\nG99 G73 X30 Y10 Z-8 R1 Q4 F60\nG80\nG00 Z10\n";
    let r = check_from(bad, 3.0, 10.0, true);
    assert_eq!((r.holes, r.faults.len()), (1, 1), "{:#?}", r.faults);
    assert!(r.faults[0].contains("at Z1, below the hop Z3"), "{:#?}", r.faults);
    // Without `from_start` the first hole's approach is not watched.
    assert!(check(bad, 3.0, 10.0).faults.is_empty());
    // The seated shape passes.
    let good = "G00 X10 Y10 Z10\nG38.2 X10 Y10 Z0 F30\nG91 G1 Z1 F300\nG90\nG0 Z3\nG0 X30 Y10\nG0 Z1\n\
                G99 G73 X30 Y10 Z-8 R1 Q4 F60\nG80\nG0 Z10\n";
    let r = check_from(good, 3.0, 10.0, true);
    assert_eq!((r.holes, r.faults.len()), (1, 0), "{:#?}", r.faults);
}
