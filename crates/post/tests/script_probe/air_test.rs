//! The Haas post's airTest option (#5320): an empty spindle moves X Y Z and
//! A together and nothing cuts, as in an air-cut test (#5315). No T.. M6, no G43,
//! no spindle start and no coolant; M5 before the first move; feeds with the
//! spindle stopped are posted, G93 where they turn A. A stream made for a
//! tool (a tool change, a spindle speed) is refused, never posted without
//! them. Without the option the same stream is refused as feeds with the
//! spindle stopped (#1359): the option is what lets it by. The command-line
//! post states the program's number and comment (#258), as the app does.
//!
//! Provenance: our own synthetic stream on the shipped HRT210 machine.
//!
//! Gate map (M4.4): covers haas.cps (onOpen, startPreamble, spindleStopped,
//! endPreamble), post::engine, the post bin's --program / --comment.

use camcraft_post::machine::parse_mch;
use camcraft_post::post::{engine, machine};
use serde_json::json;
use std::path::{Path, PathBuf};
use std::process::Command;

fn repo(rel: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").join(rel)
}

fn read(rel: &str) -> String {
    std::fs::read_to_string(repo(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"))
}

/// One operation: a rapid to the start, then two feeds that turn the
/// tool's angle (millidegrees) while X Y Z move. `head` goes before the
/// SECTION: a TOOL record or a spindle speed.
fn stream(head: &str) -> String {
    format!(
        "; HSMW-CNC v1\nPARAM WorkOffset 1\nPARAM OperationName AIR\n{head}SECTION AIR\n\
         Rapid X -50000 Y 20000 Z 250000 A -60000 B 0 C 0\n\
         Feed X -51000 Y 21000 Z 249000 F 120000 A -59000 B 0 C 0\n\
         Feed X -52000 Y 22000 Z 248000 F 120000 A -58000 B 0 C 0\nENDSECTION\n"
    )
}

fn post(head: &str, air: bool) -> Result<engine::PostOutput, String> {
    let m = parse_mch(&read("assets/machines/haas-vf2-hrt210.mch")).expect("the machine");
    let opts = json!({ "Units": "mm", "airTest": air });
    engine::run_with(&read("assets/posts/haas.cps"), &machine::mirror(&m), &stream(head), &opts)
        .map_err(|e| e.to_string())
}

/// The program's blocks as words, comments dropped.
fn blocks(program: &str) -> Vec<Vec<String>> {
    program
        .lines()
        .map(|l| l.split('(').next().unwrap_or("").split_whitespace().map(str::to_owned).collect())
        .collect()
}

fn moves(ws: &[String]) -> bool {
    ws.iter().any(|w| w.len() > 1 && matches!(&w[..1], "X" | "Y" | "Z"))
}

#[test]
fn an_air_test_moves_with_no_tool_and_the_spindle_stopped() {
    let out = post("", true).expect("an air test posts");
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    assert!(out.program.contains("(AIR TEST - SPINDLE EMPTY AND STOPPED - NOTHING CUTS)"), "{}", out.program);
    let bs = blocks(&out.program);
    for ws in &bs {
        for w in ws {
            assert!(
                !matches!(w.as_str(), "M6" | "G43" | "M3" | "M4" | "M8" | "M88") && !w.starts_with('S'),
                "{w} in an air test:\n{}",
                out.program
            );
        }
    }
    let stop = bs.iter().position(|ws| ws.iter().any(|w| w == "M5")).expect("M5");
    let first = bs.iter().position(|ws| moves(ws)).expect("a move");
    assert!(stop < first, "M5 after the first move:\n{}", out.program);
    let turning: Vec<&Vec<String>> = bs.iter().filter(|ws| ws.iter().any(|w| w == "G1") && ws.iter().any(|w| w.starts_with('A'))).collect();
    assert!(turning.len() >= 2 && turning[0].iter().any(|w| w == "G93"), "{}", out.program);
    assert!(turning.iter().all(|ws| ws.iter().any(|w| w.starts_with('F'))), "a G93 block without F:\n{}", out.program);
    let g94 = bs.iter().rposition(|ws| ws.iter().any(|w| w == "G94")).expect("G94");
    let last_turn = bs.iter().rposition(|ws| ws.iter().any(|w| w == "G1") && ws.iter().any(|w| w.starts_with('A'))).expect("a turn");
    assert!(g94 > last_turn, "the program leaves G93 on:\n{}", out.program);
}

#[test]
fn without_the_option_the_same_stream_is_refused_as_a_stopped_spindle() {
    let out = post("", false).expect("the post runs");
    assert!(out.warnings.iter().any(|w| w.contains("spindle stopped")), "{:?}", out.warnings);
    assert!(!out.program.contains("G93"), "{}", out.program);
}

#[test]
fn a_tool_change_or_a_spindle_start_refuses_the_air_test() {
    let tool = post("TOOL 20 PROBE\n", true).expect_err("a tool change is refused");
    assert!(tool.contains("air test") && tool.contains("T20"), "{tool}");
    let spin = post("PARAM SpindleSpeed 1000\n", true).expect_err("a spindle start is refused");
    assert!(spin.contains("nothing turns"), "{spin}");
}

#[test]
fn the_command_line_post_states_the_program_number_and_comment() {
    let dir = std::env::temp_dir().join(format!("camcraft_air_test_cli_{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let (cnc, nc) = (dir.join("air.cnc"), dir.join("air.nc"));
    std::fs::write(&cnc, stream("")).expect("write the stream");
    let r = Command::new(env!("CARGO_BIN_EXE_post"))
        .args(["--machine"])
        .arg(repo("assets/machines/haas-vf2-hrt210.mch"))
        .args(["--units", "mm", "--option", "airTest=true", "--program", "1234", "--comment", "AIR CHECK"])
        .arg(repo("assets/posts/haas.cps"))
        .arg(&cnc)
        .arg(&nc)
        .output()
        .expect("run post");
    let program = std::fs::read_to_string(&nc).unwrap_or_default();
    let _ = std::fs::remove_dir_all(&dir);
    assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
    assert!(program.lines().nth(1) == Some("O01234 (AIR CHECK)"), "{program}");
    let bad = Command::new(env!("CARGO_BIN_EXE_post")).args(["--program", "two", "a", "b", "c"]).output().expect("run post");
    assert!(!bad.status.success() && String::from_utf8_lossy(&bad.stderr).contains("whole number"));
}
