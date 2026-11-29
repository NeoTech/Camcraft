//! Hurco WinMax (NC) post: the limits the control states (#2573 review fix round 3).
//! A tap feed holds its pitch, a feed never writes as zero, a left-hand
//! floating tap and a radius offset register above D200 are refused by name,
//! and the Explain G-code option writes its comments.
//! Provenance: Hurco WinMax Mill NC Programming online help (Special Program
//! Support: tapping; Tool and Radius Offsets (G40-G49)); project
//! assets/posts/AGENTS.md (Explain, "Refuse, never lie").
//! Gate map: covers assets/posts/hurco-winmax.cps, camcraft_post::post::engine.

use super::hurco_winmax_isnc::read;
use camcraft_post::machine::parse_mch;
use camcraft_post::post::{engine, machine, PostError};
use serde_json::{json, Value};

fn cps() -> String {
    read("assets/posts/hurco-winmax.cps")
}

fn vm10i() -> Value {
    machine::mirror(&parse_mch(&read("assets/machines/hurco-vm10i.mch")).expect("hurco-vm10i.mch parses"))
}

/// One hole: `cycle` at `rpm` with the feed `feed_um` (0.001 mm/min), `pre` after the operation name.
fn hole(pre: &str, cycle: &str, rpm: &str, feed_um: u64) -> String {
    let lines = [
        "; HSMW-CNC v1".to_owned(),
        "PARAM WorkOffset 1".to_owned(),
        "PARAM ClearancePlane 25".to_owned(),
        "PARAM RetractPlane 5".to_owned(),
        "TOOL 1 M2 TAP".to_owned(),
        format!("PARAM SpindleSpeed {rpm}"),
        "PARAM OperationName Hole".to_owned(),
        pre.to_owned(),
        "SECTION".to_owned(),
        "Rapid X 0 Y 0 Z 5000".to_owned(),
        format!("CYCLE {cycle} X 0 Y 0 R 2000 Z -10000 Q 2000 P 0 F {feed_um}"),
        "Rapid X 0 Y 0 Z 2000".to_owned(),
        format!("Plunge X 0 Y 0 Z -10000 F {feed_um}"),
        "Rapid X 0 Y 0 Z 2000".to_owned(),
        "ENDSECTION".to_owned(),
    ];
    let mut text = String::new();
    for line in lines.iter().filter(|l| !l.is_empty()) {
        text.push_str(line);
        text.push('\n');
    }
    text
}

const REVERSE: &str = "PARAM MillSpindle reverse";

fn posted(stream: &str, opt: &Value) -> String {
    let out = engine::run_with(&cps(), &vm10i(), stream, opt).expect("the stream posts");
    assert!(out.warnings.is_empty(), "{:?}\n{}", out.warnings, out.program);
    out.program
}

/// The refusal text of a stream that must not post.
fn refusal(res: Result<engine::PostOutput, PostError>) -> String {
    match res {
        Err(e) => e.to_string(),
        Ok(out) => {
            assert!(!out.warnings.is_empty(), "expected a refusal, got:\n{}", out.program);
            out.warnings.iter().map(|w| w.to_string()).collect::<Vec<_>>().join(" | ")
        }
    }
}

fn f_word<'a>(program: &'a str, g: &str) -> &'a str {
    let line = program
        .lines()
        .find(|l| l.split_whitespace().any(|w| w == g))
        .unwrap_or_else(|| panic!("no {g} block:\n{program}"));
    line.split_whitespace().find(|w| w.starts_with('F')).unwrap_or_else(|| panic!("no F word: {line}"))
}

#[test]
fn hurco_tap_feed_holds_the_pitch_in_mm_and_inch() {
    // A 0.3 mm pitch at 115 rpm is 34.5 mm/min: F35 would cut a 0.30435 mm pitch.
    let stream = hole("", "TAP", "115", 34_500);
    assert_eq!(f_word(&posted(&stream, &json!({})), "G84.2"), "F34.5");
    assert_eq!(f_word(&posted(&stream, &json!({ "Units": "inch" })), "G84.2"), "F1.3583");
    let floating = hole("", "FLOATINGTAP", "115", 34_500);
    assert_eq!(f_word(&posted(&floating, &json!({})), "G84"), "F34.5");
    // A whole feed keeps its form: the recorded programs do not move.
    assert_eq!(f_word(&posted(&hole("", "TAP", "1000", 250_000), &json!({})), "G84.2"), "F250");
}

#[test]
fn hurco_tap_whose_written_pitch_differs_is_refused_by_name() {
    // 0.0014 mm/min writes as F0.001: the written pitch is not the stated one.
    let stream = hole("", "TAP", "3", 1).replace(" F 1\n", " F 1.4\n");
    let res = engine::run_with(&cps(), &vm10i(), &stream, &json!({}));
    if let Ok(out) = &res {
        assert!(!out.program.contains("G84.2"), "the tap was written:\n{}", out.program);
    }
    let why = refusal(res);
    assert!(why.contains("refused"), "{why}");
}

#[test]
fn hurco_feed_that_writes_as_zero_is_refused_by_name() {
    // 0.3 mm/min rounds to F0 in mm output.
    let why = refusal(engine::run_with(&cps(), &vm10i(), &hole("", "DEEP", "1000", 300), &json!({})));
    assert!(why.contains("writes as F0"), "{why}");
    let linear = [
        "; HSMW-CNC v1",
        "PARAM ClearancePlane 10",
        "TOOL 1 EM",
        "PARAM SpindleSpeed 5000",
        "SECTION",
        "Rapid X 0 Y 0 Z 10000",
        "Feed X 0 Y 0 Z -1000 F 300",
        "ENDSECTION",
        "",
    ]
    .join("\n");
    let why = refusal(engine::run_with(&cps(), &vm10i(), &linear, &json!({})));
    assert!(why.contains("linear move feed") && why.contains("writes as F0"), "{why}");
    let arc = linear.replace(
        "Feed X 0 Y 0 Z -1000 F 300",
        "Feed X 0 Y 0 Z -1000 F 400000\nArc CW X 8000 Y 0 Z -1000 F 300 I 4000 J 0",
    );
    let res = engine::run_with(&cps(), &vm10i(), &arc, &json!({}));
    if let Ok(out) = &res {
        assert!(!out.program.lines().any(|l| l.starts_with("G02")), "the arc was written:\n{}", out.program);
    }
    let why = refusal(res);
    assert!(why.contains("arc feed") && why.contains("writes as F0"), "{why}");
}

/// Each probe move (G31 touch, G31 guard, back-off) with a feed that writes as F0 is refused by name.
#[test]
fn hurco_probe_feed_that_writes_as_zero_is_refused_by_name() {
    let stream = read("crates/post/tests/recorded/streams/probe.cnc");
    let cases = [
        ("GUARD 30000 30000 25000 F 300000", "probe move G31 feed"),
        ("TOUCH 43000 30000 15000 EXPECT 38000 30000 15000 F 300000 M -", "probe move G31 feed"),
        ("RETREAT -1000 0 0 EXPECT 37000 30000 15000 F 300000", "probe back-off feed"),
    ];
    for (line, what) in cases {
        assert!(stream.contains(line), "the recorded probe stream has no line {line:?}");
        let slow = stream.replacen(line, &line.replacen(" F 300000", " F 300", 1), 1);
        let res = engine::run_with(&cps(), &json!({}), &slow, &json!({}));
        if let Ok(out) = &res {
            // The refused move is not written: each G31 and each back-off that posts keeps a feed above zero.
            for l in out.program.lines().filter(|l| l.contains("G31") || l.contains("G91 G01")) {
                let f = l.split_whitespace().find_map(|w| w.strip_prefix('F')).unwrap_or("");
                assert!(f.parse::<f64>().is_ok_and(|v| v > 0.0), "{line}: a probe move posted without a feed: {l}");
            }
        }
        let why = refusal(res);
        assert!(why.contains(what) && why.contains("writes as F0"), "{line}: {why}");
    }
}

#[test]
fn hurco_left_hand_floating_tap_is_refused_by_name() {
    let stream = hole(REVERSE, "FLOATINGTAP", "600", 600_000);
    let res = engine::run_with(&cps(), &vm10i(), &stream, &json!({}));
    if let Ok(out) = &res {
        let wrote = out.program.lines().any(|l| l.split_whitespace().any(|w| w == "G84"));
        assert!(!wrote, "G84 written after M4:\n{}", out.program);
    }
    let why = refusal(res);
    assert!(why.contains("left-hand floating tapping is refused"), "{why}");
    // The right-hand floating tap and the left-hand rigid tap still post.
    assert!(posted(&hole("", "FLOATINGTAP", "600", 600_000), &json!({})).contains("G84 "));
    assert!(posted(&hole(REVERSE, "TAP", "600", 600_000), &json!({})).contains("G84.3 "));
}

fn comp(tool: u32, side: &str) -> String {
    [
        "; HSMW-CNC v1".to_owned(),
        "PARAM SpindleSpeed 5000".to_owned(),
        "PARAM ClearancePlane 10".to_owned(),
        format!("TOOL {tool} EM6"),
        "SECTION".to_owned(),
        "Rapid X -5000 Y 0 Z 10000".to_owned(),
        "Plunge X -5000 Y 0 Z -2000 F 200000".to_owned(),
        format!("COMP {side} 3000"),
        "Feed X 0 Y 0 Z -2000 F 400000".to_owned(),
        "Feed X 20000 Y 0 Z -2000 F 400000".to_owned(),
        "COMP OFF".to_owned(),
        "Feed X 25000 Y 0 Z -2000 F 400000".to_owned(),
        "ENDSECTION".to_owned(),
        String::new(),
    ]
    .join("\n")
}

#[test]
fn hurco_radius_offset_register_above_d200_is_refused_by_name() {
    assert!(posted(&comp(200, "LEFT"), &json!({})).contains("G41 D200 G01"));
    assert!(posted(&comp(1, "RIGHT"), &json!({})).contains("G42 D1 G01"));
    for (tool, side) in [(562, "LEFT"), (201, "RIGHT")] {
        let res = engine::run_with(&cps(), &vm10i(), &comp(tool, side), &json!({}));
        if let Ok(out) = &res {
            assert!(!out.program.contains(&format!("D{tool}")), "D{tool} written:\n{}", out.program);
        }
        let why = refusal(res);
        assert!(why.contains("D01..D200") && why.contains(&format!("tool {tool}")), "{why}");
    }
}

#[test]
fn hurco_explain_option_writes_comments_and_keeps_each_block() {
    let stream = hole("", "DRILL", "1500", 60_000);
    let plain = posted(&stream, &json!({}));
    let said = posted(&stream, &json!({ "Explain": true }));
    assert_ne!(plain, said, "Explain must write its comments");
    let (off, on): (Vec<_>, Vec<_>) = (plain.lines().collect(), said.lines().collect());
    assert_eq!(off.len(), on.len(), "Explain keeps the block count");
    for (a, b) in off.iter().zip(&on) {
        assert!(b.starts_with(a), "Explain changed a block: {a:?} -> {b:?}");
        assert!(b.len() <= 80 || a == b, "an explained block is longer than 80 characters: {b}");
    }
    let change = on.iter().find(|l| l.starts_with("T1 M6")).expect("tool change block");
    assert!(change.contains('(') && change.contains("TOOL CHANGE"), "{change}");
}
