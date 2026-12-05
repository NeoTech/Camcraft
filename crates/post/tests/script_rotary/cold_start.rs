//! The Haas post's coldStart and toolChangeXY options: a machinist's two rules for a trunnion mill.
//!
//! The tool change: coolant and spindle off for the change, Z all the way to the top, the table moved in X and Y to a
//! safe place, and A and B not moved during the change. After it, at the top of Z: brakes off, the table turned,
//! brakes on; only then the spindle and the coolant; then the approach.
//!
//! The restart: the program can be started at the N of any operation, after a reset, with any tool in the spindle and
//! the table at any angle. So every operation starts at its own N and states all it needs: the safe start and its work
//! offset, its tool called again (a Haas skips a change to the tool already in the spindle when Setting 49 is on), G43 H,
//! the table turned, the spindle, the coolant, and an approach that states X, Y and Z, every feed its F.
//!
//! Provenance: our own synthetic stream on the A B test trunnion of `ab_trunnion_pass`; made-up numbers.
//!
//! Gate map: covers haas.cps (startPreamble, toolChangePlace, coldTurn, trunFor, block), post::engine.

use crate::ab_trunnion_pass::trunnion;
use camcraft_post::post::engine;
use serde_json::json;

const HAAS: &str = include_str!("../../../../assets/posts/haas.cps");

/// One operation: up, down 28 at feed, up. `turn` is its PARAM PartTurn, or none for an upright setup.
fn op(name: &str, tool: &str, rpm: u32, turn: Option<&str>) -> String {
    let t = turn.map(|r| format!("PARAM PartTurn {r}\nPARAM PartShift 0 0 0\n")).unwrap_or_default();
    format!(
        "PARAM OperationName {name}\n{t}TOOL {tool}\nPARAM SpindleSpeed {rpm}\nSECTION\nRapid X 0 Y 0 Z 30000\n\
         Feed X 0 Y 0 Z 2000 F 500000\nFeed X 5000 Y 0 Z 2000 F 500000\nRapid X 5000 Y 0 Z 30000\nENDSECTION\n"
    )
}

/// The part turned 30 degrees about X.
const TURN: &str = "1 0 0 0 0.866025404 -0.5 0 0.5 0.866025404";

/// Three operations: T1 upright, then T2 turned twice (the second on the tool already in the spindle).
fn three() -> String {
    format!("; HSMW-CNC v1\n{}{}{}", op("FACE", "1 FACE50", 5000, None), op("SIDE", "2 EM12", 8000, Some(TURN)), op("SIDE2", "2 EM12", 8000, Some(TURN)))
}

fn post(opts: serde_json::Value) -> String {
    let out = engine::run_with(HAAS, &trunnion("B", "tool_rh"), &three(), &opts).expect("posts");
    assert!(out.warnings.is_empty(), "{:?}\n{}", out.warnings, out.program);
    out.program
}

fn cold() -> String {
    post(json!({ "Units": "mm", "trunnionSetups": "index", "rotaryBrake": true, "coldStart": true, "toolChangeXY": "-500 -20" }))
}

/// Each block's words, the N kept, comments dropped.
fn blocks(program: &str) -> Vec<Vec<String>> {
    program
        .lines()
        .map(|l| l.split('(').next().unwrap_or("").split_whitespace().map(str::to_owned).collect::<Vec<_>>())
        .filter(|b| !b.is_empty() && b[0] != "%")
        .collect()
}

fn has(b: &[String], w: &str) -> bool {
    b.iter().any(|x| x == w)
}

fn letter(b: &[String], l: char) -> bool {
    b.iter().any(|x| x.starts_with(l) && x[1..].starts_with(|c: char| c == '-' || c == '.' || c.is_ascii_digit()))
}

/// The first block at or after `from` that matches.
fn find(bs: &[Vec<String>], from: usize, f: impl Fn(&[String]) -> bool) -> usize {
    (from..bs.len()).find(|&i| f(&bs[i])).unwrap_or_else(|| panic!("not found after block {from}: {bs:?}"))
}

#[test]
fn a_tool_change_is_made_cold_at_the_top_of_z_with_the_table_parked_and_a_and_b_left_alone() {
    let p = cold();
    let bs = blocks(&p);
    let changes: Vec<usize> = (0..bs.len()).filter(|&i| has(&bs[i], "M6")).collect();
    assert_eq!(changes.len(), 3, "{p}");
    for &i in &changes {
        // Z to the top, then X Y to the stated place, both in machine coordinates, just before the change.
        assert_eq!(bs[i - 2], ["G53", "G0", "Z0."], "{p}");
        assert_eq!(bs[i - 1], ["G53", "G0", "X-500.", "Y-20."], "{p}");
        // Spindle and coolant off since the last cut; no A or B since then either.
        let last_cut = (0..i).rev().find(|&j| has(&bs[j], "G1")).unwrap_or(0);
        let between = &bs[last_cut..i];
        assert!(between.iter().any(|b| has(b, "M5")) && between.iter().any(|b| has(b, "M9")), "{p}");
        assert!(!between.iter().any(|b| has(b, "M3") || has(b, "M4") || has(b, "M8")), "{p}");
        assert!(!between.iter().any(|b| letter(b, 'A') || letter(b, 'B')), "A or B moves in a tool change:\n{p}");
        // After the change, at the top: brakes off, the table turned, brakes on; then the spindle, the coolant, the approach.
        assert!(bs[i + 1][0] == "G43" && letter(&bs[i + 1], 'H'), "{p}");
        let turn = find(&bs, i, |b| letter(b, 'A') && letter(b, 'B'));
        let lift = (i..turn).rev().find(|&j| bs[j][0] == "G53").expect("a lift before the turn");
        assert_eq!(bs[lift], ["G53", "G0", "Z0."], "{p}");
        assert_eq!(bs[turn - 2..turn], [["M11"], ["M13"]], "{p}");
        assert_eq!(bs[turn + 1..turn + 3], [["M10"], ["M12"]], "{p}");
        let spin = find(&bs, i, |b| has(b, "M3"));
        let cool = find(&bs, i, |b| has(b, "M8"));
        let xy = find(&bs, i, |b| b[0] == "G0" && letter(b, 'X') && letter(b, 'Y'));
        assert!(turn < spin && spin < cool && cool < xy, "turn {turn}, spindle {spin}, coolant {cool}, approach {xy}:\n{p}");
    }
}

#[test]
fn every_operation_starts_cold_at_its_own_n_so_the_program_can_be_started_there() {
    let p = cold();
    let bs = blocks(&p);
    let starts: Vec<usize> = (0..bs.len()).filter(|&i| bs[i][0].starts_with('N')).collect();
    assert_eq!(starts.len(), 3, "one N per operation:\n{p}");
    let ns: Vec<u32> = starts.iter().map(|&i| bs[i][0][1..].parse().expect("an N number")).collect();
    assert!(ns.windows(2).all(|w| w[0] < w[1]), "{ns:?}");
    for (k, &i) in starts.iter().enumerate() {
        let end = starts.get(k + 1).copied().unwrap_or(bs.len());
        let first_cut = find(&bs, i, |b| has(b, "G1"));
        assert!(first_cut < end, "{p}");
        let head = &bs[i..first_cut];
        // The safe start on the N block itself.
        for w in ["G17", "G90", "G94", "G40", "G49", "G80"] {
            assert!(has(&bs[i], w), "N{} lacks {w}:\n{p}", ns[k]);
        }
        // Everything the operation needs, stated between its N and its first cut, the same tool's second operation too.
        for (what, ok) in [
            ("M5", head.iter().any(|b| has(b, "M5"))),
            ("M9", head.iter().any(|b| has(b, "M9"))),
            ("T.. M6", head.iter().any(|b| has(b, "M6") && letter(b, 'T'))),
            ("G43 H", head.iter().any(|b| has(b, "G43") && letter(b, 'H'))),
            ("A and B", head.iter().any(|b| letter(b, 'A') && letter(b, 'B'))),
            ("S and M3", head.iter().any(|b| letter(b, 'S') && has(b, "M3"))),
            ("M8", head.iter().any(|b| has(b, "M8"))),
            ("an X Y approach", head.iter().any(|b| b[0] == "G0" && letter(b, 'X') && letter(b, 'Y'))),
            ("a Z approach", head.iter().any(|b| b[0] == "G0" && letter(b, 'Z'))),
        ] {
            assert!(ok, "N{} does not state {what} before its first cut:\n{p}", ns[k]);
        }
        let cut = &bs[first_cut];
        assert!(letter(cut, 'X') && letter(cut, 'Y') && letter(cut, 'Z') && letter(cut, 'F'), "{p}");
    }
}

/// [`three`] with its third operation running on with the tool already in the spindle: it has no TOOL record.
fn runs_on() -> String {
    let third = op("SIDE2", "2 EM12", 8000, Some(TURN)).replace("TOOL 2 EM12\n", "");
    format!("; HSMW-CNC v1\n{}{}{}", op("FACE", "1 FACE50", 5000, None), op("SIDE", "2 EM12", 8000, Some(TURN)), third)
}

#[test]
fn an_operation_that_runs_on_with_its_tool_calls_it_again_when_cold() {
    let run = |opts: serde_json::Value| engine::run_with(HAAS, &trunnion("B", "tool_rh"), &runs_on(), &opts).expect("posts").program;
    let warm = run(json!({ "Units": "mm", "trunnionSetups": "index", "rotaryBrake": true }));
    assert_eq!(warm.matches("M6").count(), 2, "without coldStart the third operation runs on with T2:\n{warm}");
    let cold = run(json!({ "Units": "mm", "trunnionSetups": "index", "rotaryBrake": true, "coldStart": true, "toolChangeXY": "-500 -20" }));
    assert_eq!(cold.matches("M6").count(), 3, "cold, the third operation calls T2 again:\n{cold}");
    let last = cold.rfind("M6").expect("a tool call");
    assert!(cold[last..].contains("G43") && cold[..last].rfind('\n').is_some_and(|i| cold[i..last].contains("T2")), "{cold}");
}

#[test]
fn without_the_options_the_program_is_as_it_was() {
    let base = json!({ "Units": "mm", "trunnionSetups": "index", "rotaryBrake": true });
    let p = post(base);
    assert!(!p.lines().any(|l| l.starts_with('N')), "{p}");
    assert!(!p.contains("G53 G0 X"), "{p}");
    assert_eq!(p.matches("M6").count(), 3, "every operation calls its tool, as before:\n{p}");
    let spin = p.find("S8000 M3").expect("T2's spindle");
    assert!(spin < p.find("G0 A-30.").expect("the turn"), "without coldStart the spindle starts before the turn, as before:\n{p}");
}

#[test]
fn a_tool_change_place_that_is_not_two_numbers_is_refused() {
    let opts = json!({ "Units": "mm", "trunnionSetups": "index", "toolChangeXY": "-500" });
    let e = engine::run_with(HAAS, &trunnion("B", "tool_rh"), &three(), &opts).expect_err("refused");
    assert!(e.to_string().contains("toolChangeXY"), "{e}");
}
