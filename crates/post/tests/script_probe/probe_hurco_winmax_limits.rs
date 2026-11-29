//! Hurco WinMax (NC) probing: the written tolerance and the branch labels
//! (#2573 review fix round 3). A tolerance is never written wider than
//! stated, and no sequence number takes the number of a probe branch target.
//! Provenance: Hurco public NCPP Variable Summary (#3020, #3000) and the NC
//! Part Programming Principles help (sequence numbers); our own probe stream.
//! Gate map (M4.4): covers assets/posts/hurco-winmax.cps, camcraft_post::post::engine.

use camcraft_post::post::engine;
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::path::Path;

fn read(path: &str) -> String {
    std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").join(path)).expect("test input exists")
}

fn run(stream: &str, opt: &Value) -> Result<engine::PostOutput, camcraft_post::post::PostError> {
    engine::run_with(&read("assets/posts/hurco-winmax.cps"), &json!({}), stream, opt)
}

fn post(stream: &str, opt: &Value) -> String {
    let out = run(stream, opt).expect("probe stream posts");
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    out.program
}

fn units(inch: bool) -> Value {
    json!({ "Units": if inch { "inch" } else { "mm" } })
}

/// The `LE` limits of the tolerance checks, as written.
fn limits(program: &str) -> Vec<f64> {
    program
        .lines()
        .filter_map(|l| l.strip_prefix("IF[ABS[#")?.split_once("]LE")?.1.split_once("]GOTO"))
        .map(|(limit, _)| limit.parse().expect("numeric limit"))
        .collect()
}

#[test]
fn probe_tolerance_is_never_written_wider_than_stated() {
    let original = read("crates/post/tests/recorded/streams/probe.cnc");
    let tight = original.replace(" TOL 500 ", " TOL 13 ");
    assert_ne!(tight, original, "the recorded stream states no TOL 500: update this variant");
    // (stream, stated mm, inch, written)
    for (stream, stated, inch, want) in
        [(&tight, 0.013, false, 0.013), (&tight, 0.013, true, 0.0005), (&original, 0.5, false, 0.5), (&original, 0.5, true, 0.0196)]
    {
        let program = post(stream, &units(inch));
        let got = limits(&program);
        assert_eq!(got.len(), 2, "one limit for each axis:\n{program}");
        for limit in got {
            assert!((limit - want).abs() < 1e-9, "inch={inch}: LE{limit}, want {want}");
            let written_mm = if inch { limit * 25.4 } else { limit };
            assert!(written_mm <= stated + 1e-9, "inch={inch}: {written_mm} mm is wider than {stated} mm");
        }
    }
    // A limit below the output step is refused, never written as LE0.
    let tiny = original.replace(" TOL 500 ", " TOL 1 ");
    match run(&tiny, &units(true)) {
        Err(e) => assert!(e.to_string().contains("probe tolerance"), "{e}"),
        Ok(o) => {
            assert!(o.warnings.iter().any(|w| w.to_string().contains("probe tolerance")), "{:?}\n{}", o.warnings, o.program);
            assert!(limits(&o.program).is_empty(), "a limit was written:\n{}", o.program);
        }
    }
}

#[test]
fn sequence_numbers_never_take_a_probe_branch_label() {
    let stream = read("crates/post/tests/recorded/streams/probe.cnc");
    for (start, step) in [(8993, 1), (9001, 1), (10, 5), (8990, 7)] {
        let opt = json!({ "showSequenceNumbers": "always", "sequenceNumberStart": start, "sequenceNumberIncrement": step });
        let program = post(&stream, &opt);
        let lines: Vec<&str> = program.lines().collect();
        let mut seen = BTreeSet::new();
        let mut targets = 0;
        for line in &lines {
            let mut words = line.split_whitespace();
            let Some(n) = words.next().and_then(|w| w.strip_prefix('N')).and_then(|n| n.parse::<u32>().ok()) else { continue };
            assert!(seen.insert(n), "start {start} step {step}: N{n} labels two blocks:\n{program}");
            match words.next() {
                None => targets += 1,
                Some(next) => {
                    assert!(!next.starts_with('N'), "start {start}: two N words on one block: {line}");
                    assert!(!(9001..=9999).contains(&n), "start {start} step {step}: sequence number N{n} is in the label range: {line}");
                }
            }
        }
        // Each branch has exactly one target: the bare label after its alarm.
        let gotos: Vec<(usize, u32)> = lines
            .iter()
            .enumerate()
            .filter_map(|(i, l)| l.split_once("GOTO").map(|(_, n)| (i, n.trim().parse().expect("label"))))
            .collect();
        assert!(!gotos.is_empty(), "the stream probes:\n{program}");
        assert_eq!(gotos.len(), targets, "one target for each branch:\n{program}");
        for (i, label) in gotos {
            assert!(lines[i + 1].contains("#3000="), "the alarm follows its branch: {}", lines[i + 1]);
            assert_eq!(lines[i + 2], format!("N{label}"), "the target is the bare label after the alarm");
        }
    }
}
