//! #9520: the T map states a tool that follows a hole that another tool made (`tap`,
//! `reamer`, `bore`, `counterbore` or `thread-mill`). The entry check reads the centre of
//! such a tool only, and it does not judge the depth against the flute. The two cases of the
//! issue are in `entry.rs`.
//!
//! Gate map: covers camcraft-simview src/check/tmap.rs, src/check/args.rs,
//! src/check/cutter.rs, src/check/entry.rs and src/check/entry_feed.rs.
//!
//! Provenance: our own programs. The five kinds are those that the plunge law of #7967
//! names (`docs/decisions/7967-nc-plunge-check.md`).

use camcraft_simview::check::args::{parse, Args, HoleTool, Parsed};

use super::{check, text, tmp, STOCK};

/// T1 makes a hole at X0 Y0 down to `hole` (line 8). T2 starts at Z1 over the hole and
/// feeds to `feed` (line 15).
fn program(hole: &str, feed: &str) -> String {
    format!(
        "G21\nG90 G17 G94 G54 G40 G49 G80\nT1 M6\nG43 H1\nS3000 M3\nG0 X0. Y0. Z10.\nG0 Z1.\nG1 {hole} F150.\nG0 Z10.\n\
         T2 M6\nG43 H2\nS500 M3\nG0 X0. Y0. Z10.\nG0 Z1.\nG1 {feed} F100.\nG0 Z10.\nM5\nM30\n"
    )
}

/// The hole is 9 mm deep, and T2 feeds 7 mm down it.
fn follow() -> String {
    program("Z-9.", "Z-7.")
}

const BODY: &str = "flute=20:holder=40x50";
const NOTE: &str = "note        T2: a tap, a tool that follows a hole: a straight plunge is a finding only where material stands at its centre, \
and its depth is not judged against its flute length";
const KINDS: &str = "tap, reamer, bore, counterbore, thread-mill";

fn run(name: &str, body: &str, tools: &str) -> (Option<i32>, String) {
    let nc = tmp(&format!("hole-{name}.nc"), body);
    let o = check(&[&nc, "--dialect", "fanuc", "--stock", STOCK, "--tools", tools, "--start", "0,0,100"]);
    (o.status.code(), text(&o))
}

fn parsed(tools: &str) -> Result<Args, String> {
    let raw: Vec<String> = ["hole.nc", "--dialect", "fanuc", "--stock", STOCK, "--tools", tools].iter().map(|s| (*s).to_owned()).collect();
    match parse(&raw)? {
        Parsed::Run(a) => Ok(*a),
        Parsed::Help => Err("the help text".to_owned()),
    }
}

#[test]
fn the_t_map_keeps_the_kind_and_such_a_tool_has_no_edge_at_its_centre() {
    let a = parsed("T1=6:tap,T2=10:reamer:no-center-cut,T3=20:bore:corner=0.4,T4=12:flat:counterbore,T5=8:thread-mill:flute=12,T6=10").expect("each kind is good");
    let kinds: Vec<_> = a.tools.values().map(|t| (t.hole, t.center_cut, t.end_stated())).collect();
    let want = [
        (Some(HoleTool::Tap), Some(false), false),
        (Some(HoleTool::Reamer), Some(false), false),
        (Some(HoleTool::Bore), Some(false), true),
        (Some(HoleTool::Counterbore), Some(false), true),
        (Some(HoleTool::ThreadMill), Some(false), false),
        (None, None, false),
    ];
    assert_eq!(kinds, want);
    // The flute of the T map stays in the tool record: the holder law reads it.
    assert_eq!(a.tools[&5].flute, Some(12.0));
    assert_eq!(HoleTool::ThreadMill.word(), "thread-mill");
}

#[test]
fn the_t_map_refuses_a_kind_with_an_edge_at_the_centre_a_probe_and_a_second_kind() {
    let edge = |word: &str| {
        format!(
            "--tools: T1 states {word} and an edge at its centre (center-cut, ball or point=): a tool that follows a hole has none. \
             State a tool that cuts at its centre as a mill or a drill"
        )
    };
    for (tools, why) in [
        ("T1=6:tap:center-cut", edge("tap")),
        ("T1=6:center-cut:reamer", edge("reamer")),
        ("T1=6:bore:ball", edge("bore")),
        ("T1=6:point=118:counterbore", edge("counterbore")),
        ("T1=6:thread-mill:center-cut", edge("thread-mill")),
        ("T1=6:probe:tap", "--tools: T1 states probe and tap: a touch probe is not a tool that follows a hole".to_owned()),
        ("T1=6:reamer:probe:center-cut", "--tools: T1 states probe and reamer".to_owned()),
        ("T1=6:tap:reamer", format!("--tools: T1 states a kind two times ({KINDS}): a tool is of one kind")),
        ("T1=6:tap:tap", "--tools: T1 states a kind two times".to_owned()),
        ("T1=6:tap=6", "--tools: T1: unknown word \"tap=6\"".to_owned()),
        ("T1=6:taps", format!("--tools: T1: unknown word \"taps\" (flat, ball, corner=, point=, form, probe, flute=, shank=, holder=, center-cut, no-center-cut, {KINDS})")),
    ] {
        let refused = parsed(tools).expect_err(tools);
        assert!(refused.starts_with(&why), "{tools}: {refused}");
    }
    // The command says it with exit code 1, and no check runs.
    let (code, out) = run("refused", &follow(), "T1=5,T2=6:tap:center-cut");
    assert_eq!(code, Some(1), "{out}");
    assert!(out.contains("camcraft-sim: --tools: T2 states tap and an edge at its centre") && !out.contains("entry: "), "{out}");
}

// #9577 and #9520 have no rule for the two words on one tool, so the T map takes only one.
#[test]
fn the_t_map_refuses_form_with_a_kind() {
    for kind in KINDS.split(", ") {
        for tools in [format!("T1=6:form:{kind}"), format!("T1=6:{kind}:form"), format!("T1=6:{kind}:form:center-cut")] {
            let why = format!("--tools: T1 states form and {kind}: the check has no rule for a form tool that follows a hole. State form for a tool that is no cylinder, or the kind for one that is");
            assert_eq!(parsed(&tools).expect_err(&tools), why, "{tools}");
        }
    }
    let (code, out) = run("form", &follow(), "T1=5,T2=6:tap:form");
    assert_eq!(code, Some(1), "{out}");
    assert!(out.contains("camcraft-sim: --tools: T2 states form and tap") && !out.contains("entry: "), "{out}");
}

#[test]
fn a_note_names_each_tool_that_follows_a_hole() {
    let drill = format!("T1=5:{BODY}:point=118");
    let (_, out) = run("note", &follow(), &format!("{drill},T2=6:{BODY}:tap"));
    assert!(out.lines().any(|l| l == format!("{NOTE}; with no end word it is cut as a flat end")), "{out}");
    // The kind says how the tool is cut, so the note on the tools with no end does not name it.
    assert!(!out.contains("states no cutter end"), "{out}");
    let (_, out) = run("note", &follow(), &format!("{drill},T2=6:{BODY}:tap:flat"));
    assert!(out.lines().any(|l| l == NOTE), "{out}");
    // Each kind has its name. A tool that the program does not use has no note.
    for (word, name) in [("reamer", "a reamer"), ("bore", "a boring bar"), ("counterbore", "a counterbore"), ("thread-mill", "a thread mill")] {
        let (_, out) = run("note", &follow(), &format!("{drill},T2=6:{BODY}:{word}:flat,T9=8:tap"));
        assert!(out.lines().any(|l| l == NOTE.replace("a tap", name)), "{word}: {out}");
        assert_eq!(out.lines().filter(|l| l.contains("a tool that follows a hole")).count(), 1, "{word}: {out}");
    }
}

#[test]
fn a_steep_feed_of_a_tool_that_follows_a_hole_is_read_at_its_centre() {
    // T2 goes 5 mm down the hole and 1 mm to the side: 11 degrees from the tool axis, which
    // is no straight plunge and no ramp. T2 is 21 mm in a hole of 20 mm: its rim is in
    // material, and its centre is in air.
    let steep = program("Z-9.", "X1. Z-4.");
    let tools = |t2: &str| format!("T1=20:flute=30:holder=40x50:center-cut:flat,T2=21:{BODY}:flat:{t2}");
    let (_, out) = run("steep", &steep, &tools("bore"));
    assert!(out.contains("PASS        entry: each straight plunge into material (1) is"), "{out}");
    assert!(!out.contains("NOT JUDGED  entry"), "{out}");
    // The same tool as a mill with no edge at its centre is read on its disc.
    let (_, out) = run("steep", &steep, &tools("no-center-cut"));
    assert!(out.contains("NOT JUDGED  entry: line 15: T2 is not stated as centre-cutting and feeds down steeper than 30 degrees from level"), "{out}");
}

/// The lines of the entry check.
fn entry_lines(out: &str) -> Vec<&str> {
    out.lines().filter(|l| l.get(12..).is_some_and(|rest| rest.starts_with("entry: "))).collect()
}

#[test]
fn the_flute_of_a_tool_that_follows_a_hole_asks_no_question_on_the_depth() {
    // T1 leaves a floor at Z-4, and T2 feeds 2 mm into it. The probe shows the floor, and it
    // cannot prove that the 0.5 mm over the floor is air (1.6 cells of 0.3125 mm). A flute of
    // 2.25 mm is between the two depths: there a mill has a question on its depth, which is
    // a NOT JUDGED line.
    let (code, out) = run("depth", &program("Z-4.", "Z-6."), "T1=5:flute=30:holder=40x50:center-cut:flat,T2=6:flute=2.25:shank=6x30:holder=40x50:flat:tap");
    assert_eq!(code, Some(2), "{out}");
    // The flute of a tap does not limit the depth of its hole: the one finding is the centre.
    let fail = "FAIL        entry: line 15: T2 plunges straight into material at X0.000 Y0.000 Z-6.000, and it does not cut at its centre";
    assert_eq!(entry_lines(&out), [fail], "{out}");
}

#[test]
fn a_tap_cycle_and_a_reamer_cycle_are_read_at_the_centre_as_a_feed_is() {
    // T2 goes down with a canned cycle (line 14), from the R level at Z2 to Z-5: a G84 with
    // the tap of 6 mm after a drill of 5 mm, and a G85 with the reamer of 10 mm after 9.6 mm.
    // (Not 9.8 mm: with its cell of 0.6125 mm the entry check reads no plunge into the
    // 10 mm of this stock, for each tool. That is #9598.)
    let cycle = |hole: &str, word: &str| program(hole, "Z-5.").replace("G0 Z1.\nG1 Z-5. F100.\n", &format!("{word} X0. Y0. Z-5. R2. F100.\nG80\n"));
    for (word, drill, size, kind) in [("G84", "5", "6", "tap"), ("G85", "9.6", "10", "reamer")] {
        let tools = format!("T1={drill}:flute=30:holder=40x50:center-cut:flat,T2={size}:{BODY}:flat:{kind}");
        let in_hole = cycle("Z-9.", word);
        assert_eq!(in_hole.lines().nth(13), Some(format!("{word} X0. Y0. Z-5. R2. F100.").as_str()), "the cycle is line 14");
        // In the hole of T1, which is 9 mm deep: the one line of the entry check is its PASS.
        // (The plunge that it counts is that of T1.)
        let (_, out) = run("cycle", &in_hole, &tools);
        let lines = entry_lines(&out);
        assert!(lines.len() == 1 && lines[0].starts_with("PASS        entry: each straight plunge into material ("), "{word}: {out}");
        // With no hole (T1 stays over the stock), the cycle is the finding that the feed is.
        let (code, out) = run("cycle-solid", &cycle("Z0.5", word), &tools);
        assert_eq!(code, Some(2), "{word}: {out}");
        let fail = "FAIL        entry: line 14: T2 plunges straight into material at X0.000 Y0.000 Z-5.000, and it does not cut at its centre";
        assert_eq!(entry_lines(&out), [fail], "{word}: {out}");
    }
}

#[test]
fn check_help_names_the_kinds_of_a_tool_that_follows_a_hole() {
    let o = check(&["--help"]);
    let out = text(&o);
    assert_eq!(o.status.code(), Some(0), "{out}");
    for want in [
        "a tool that follows a hole that another tool made states its kind: `tap`,",
        "`reamer`, `bore` (a boring bar), `counterbore` or `thread-mill`. It has no",
        "stands at its centre, and the depth is not judged against its flute",
    ] {
        assert!(out.contains(want), "{want:?} is not in the help:\n{out}");
    }
}
