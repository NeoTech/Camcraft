//! The documented Hurco WinMax ISNC word set (#2573): a checker that each
//! posted Hurco program uses, and the check of each Hurco golden with it.
//!
//! Provenance: clean-room specification from Hurco WinMax Mill NC
//! Programming documentation (704-0116-101, support.hurco.com ISNC
//! dialect).
//!
//! Gate map: covers assets/posts/hurco-winmax.cps, post::post::engine.

use std::path::{Path, PathBuf};

pub(crate) fn repo(rel: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../").join(rel)
}

pub(crate) fn read(rel: &str) -> String {
    std::fs::read_to_string(repo(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"))
}

/// Strip `( ... )` comments, checking balance and clean comment characters.
fn strip_comments(line: &str) -> String {
    let mut out = String::new();
    let mut depth = 0usize;
    for ch in line.chars() {
        assert!(ch.is_ascii(), "non-ASCII char in WinMax NC line: {line}");
        match ch {
            '(' => depth += 1,
            ')' => {
                assert!(depth > 0, "unbalanced ')' in line: {line}");
                depth -= 1;
            }
            _ if depth == 0 => out.push(ch),
            _ => {}
        }
    }
    assert_eq!(depth, 0, "unbalanced '(' in line: {line}");
    out
}

/// Validate that every emitted word belongs to the documented Hurco WinMax ISNC set.
pub(crate) fn assert_isnc_words(program: &str) {
    let allowed_g = [
        "G0", "G00", "G1", "G01", "G2", "G02", "G3", "G03", "G4", "G04", "G10", "G17", "G18",
        "G19", "G20", "G21", "G28", "G31", "G40", "G41", "G42", "G43", "G49", "G53", "G54",
        "G54.1", "G55", "G56", "G57", "G58", "G59", "G68", "G69", "G73", "G80", "G81", "G82",
        "G83", "G84", "G84.2", "G84.3", "G85", "G86", "G89", "G90", "G91", "G94", "G98", "G99",
    ];
    let allowed_m = [
        "M0", "M00", "M1", "M01", "M2", "M02", "M3", "M03", "M4", "M04", "M5", "M05", "M6",
        "M06", "M7", "M07", "M8", "M08", "M9", "M09", "M30", "M126", "M127", "M140",
    ];
    let lines: Vec<&str> = program.lines().collect();
    assert!(lines.len() >= 3, "program too short");
    assert_eq!(lines.first().copied(), Some("%"), "missing leading %");
    assert_eq!(lines.last().copied(), Some("%"), "missing trailing %");

    for (idx, raw) in lines.iter().enumerate() {
        let code = strip_comments(raw);
        let trimmed = code.trim();
        if trimmed.is_empty() || trimmed == "%" {
            continue;
        }
        if trimmed.starts_with("IF[") || trimmed.starts_with('#') {
            assert!(
                trimmed.starts_with("IF[#3020EQ") || trimmed.starts_with("IF[ABS[") || trimmed.starts_with("#3000=") || trimmed.starts_with("#1"),
                "unexpected macro line {}: {raw}",
                idx + 1
            );
            continue;
        }
        let tokens: Vec<&str> = trimmed.split_whitespace().collect();
        let has_dwell = tokens.iter().any(|t| matches!(*t, "G4" | "G04" | "G82" | "G89"));
        let has_ext_or_g10 = tokens.iter().any(|t| matches!(*t, "G54.1" | "G10"));

        for w in tokens {
            if let Some(rest) = w.strip_prefix('G') {
                assert!(allowed_g.contains(&w), "line {}: undocumented G-code {w}: {raw}", idx + 1);
                let _ = rest;
            } else if w.starts_with('M') {
                assert!(allowed_m.contains(&w), "line {}: undocumented M-code {w}: {raw}", idx + 1);
            } else if let Some(n) = w.strip_prefix('O') {
                let v: u32 = n.parse().unwrap_or_else(|_| panic!("bad O word {w}"));
                assert!((1..=9999).contains(&v), "line {}: O word out of 1..9999: {w}", idx + 1);
            } else if let Some(n) = w.strip_prefix('N') {
                let _: u32 = n.parse().unwrap_or_else(|_| panic!("bad N word {w}"));
            } else if let Some(p) = w.strip_prefix('P') {
                if has_dwell {
                    assert!(p.contains('.'), "line {}: dwell P must include decimal seconds: {raw}", idx + 1);
                    let _: f64 = p.parse().unwrap_or_else(|_| panic!("bad dwell P {w}"));
                } else {
                    assert!(has_ext_or_g10, "line {}: unexpected P word {w}: {raw}", idx + 1);
                    let v: u32 = p.parse().unwrap_or_else(|_| panic!("bad integer P {w}"));
                    assert!((1..=93).contains(&v), "line {}: G54.1/G10 P out of range: {w}", idx + 1);
                }
            } else if let Some(l) = w.strip_prefix('L') {
                assert!(tokens_contain_g10(trimmed) && l == "2", "line {}: unexpected L word {w}: {raw}", idx + 1);
            } else if let Some(val) = w.strip_prefix(['X', 'Y', 'Z', 'I', 'J', 'K', 'R', 'Q']) {
                if has_ext_or_g10 && val.starts_with('[') {
                    assert!(val.ends_with(']'), "line {}: malformed G10 macro arg {w}: {raw}", idx + 1);
                } else {
                    assert!(val.contains('.'), "line {}: coordinate word {w} missing decimal point: {raw}", idx + 1);
                    let _: f64 = val.parse().unwrap_or_else(|_| panic!("bad coord {w}"));
                }
            } else if let Some(val) = w.strip_prefix(['F', 'S']) {
                let _: f64 = val.parse().unwrap_or_else(|_| panic!("bad rate {w}"));
            } else if let Some(val) = w.strip_prefix(['T', 'H', 'D']) {
                let _: u32 = val.parse().unwrap_or_else(|_| panic!("bad int word {w}"));
            } else {
                panic!("line {}: unrecognized WinMax ISNC word {w}: {raw}", idx + 1);
            }
        }
    }
}

fn tokens_contain_g10(line: &str) -> bool {
    line.split_whitespace().any(|t| t == "G10")
}

#[test]
fn every_hurco_winmax_golden_writes_only_documented_isnc_words() {
    let mut dirs = vec![
        repo("crates/post/tests/recorded/golden/hurco-winmax"),
        repo("crates/app/tests/golden/nc/hurco-winmax"),
    ];
    let mut checked = 0usize;
    while let Some(d) = dirs.pop() {
        for entry in std::fs::read_dir(&d).unwrap_or_else(|e| panic!("{}: {e}", d.display())).flatten() {
            let p = entry.path();
            if p.extension().is_some_and(|x| x == "nc") {
                assert_isnc_words(&std::fs::read_to_string(&p).expect("golden .nc"));
                checked += 1;
            }
        }
    }
    let synth = repo("crates/app/tests/golden/nc/synth_hurco-winmax.nc");
    assert_isnc_words(&std::fs::read_to_string(&synth).expect("synth_hurco-winmax.nc"));
    checked += 1;
    assert!(checked >= 20, "expected >= 20 Hurco WinMax .nc goldens, checked {checked}");
}
