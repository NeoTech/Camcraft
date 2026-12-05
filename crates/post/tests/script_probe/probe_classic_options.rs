//! A Haas classic control's probing, as opt-in post options (all off by
//! default, so every other probe test posts as before). On the classic
//! control (Haas Mill Operator's Manual 96-8000 rev V): #5063, the skip
//! Z, has the tool length applied, so a touch reads Z less the tool's
//! length (#2001-#2200) and wear (#2201-#2400); #5061-#5063 keep the LAST
//! trip, so a missed touch is caught by M79 (alarm when no skip signal
//! came) and a trip on a protected move by M78 (alarm on a skip signal),
//! not by reading the variables; a probe kept out of the magazine is
//! checked by #3026 (the tool in the spindle), never called with M6; the
//! probe is switched on and off by the blocks the probe needs; trips and
//! results go to the macro variables named.
//!
//! Provenance: the Haas manual above; our own made-up stream (round
//! numbers, no real machine's data); the machine file haas-vf7-classic.mch
//! is the repository's own (#5083, the classic control).

use camcraft_post::machine::parse_mch;
use camcraft_post::post::{engine, machine};
use serde_json::{Value, json};

const HAAS: &str = include_str!("../../../../assets/posts/haas.cps");
const VF7_CLASSIC: &str = include_str!("../../../../assets/machines/haas-vf7-classic.mch");

/// One Z touch with tool 7 at (11, 22), the rim expected at Z 18,
/// checked to 0.5.
const STREAM: &str = "; HSMW-CNC v1\nPARAM OperationName Probe1\nPARAM ToolDiameter 4.000000\n\
    PARAM ToolKind Touch probe\nPARAM SpindleSpeed 0.000000\nPARAM WorkOffset 1.000000\n\
    PARAM OriginX 0.000000\nPARAM OriginY 0.000000\nPARAM OriginZ 0.000000\n\
    PARAM ClearancePlane 40.000000\nPARAM RetractPlane 40.000000\nTOOL 7 PROBE-4\nSECTION\n\
    Rapid X 11000 Y 22000 Z 40000\nGUARD 11000 22000 20000 F 120000\n\
    TOUCH 11000 22000 16000 EXPECT 11000 22000 18000 F 30000 M 0\n\
    RETREAT 0 0 2000 EXPECT 11000 22000 20000 F 60000\nGUARD 11000 22000 40000 F 120000\n\
    FOUND CONFIRM TOL 500 AXIS Z 18000 0\nENDSECTION\n";

fn vf7() -> Value {
    machine::mirror(&parse_mch(VF7_CLASSIC).expect("the machine"))
}

fn classic() -> Value {
    json!({
        "Units": "mm", "probeSkipZ": "length", "probeOn": "G65 P9832", "probeOff": "G65 P9833",
        "probeTouchVar": 800, "probeResultVar": 890, "probeSkipAlarm": "mcode", "toolInSpindle": 7
    })
}

#[test]
fn a_classic_control_probe_posts_with_its_own_variables_alarms_and_switch() {
    let out = engine::run_with(HAAS, &vf7(), STREAM, &classic()).expect("the classic probe posts");
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    let p = &out.program;
    let lines: Vec<&str> = p.lines().map(str::trim).collect();
    let at = |s: &str| lines.iter().position(|l| l.contains(s)).unwrap_or_else(|| panic!("no {s}:\n{p}"));
    // The probe in the spindle by hand: checked, never called.
    assert!(p.contains("IF[#3026NE7]THEN#3000=101"), "{p}");
    assert!(!lines.iter().any(|l| l.split_whitespace().any(|w| w == "M6" || w == "M06")), "{p}");
    assert!(at("IF[#3026NE7]") < at("G43 H7"), "{p}");
    // Switched on before the first skip move, off after the last.
    let g31: Vec<usize> = lines.iter().enumerate().filter(|(_, l)| l.starts_with("G31")).map(|(i, _)| i).collect();
    assert_eq!(g31.len(), 3, "two protected moves and a touch:\n{p}");
    assert!(at("G65 P9832") < g31[0] && at("G65 P9833") > g31[2], "{p}");
    // Protected moves alarm on a trip, the touch when nothing trips.
    assert!(lines[g31[0]].ends_with("M78") && lines[g31[2]].ends_with("M78"), "{p}");
    assert!(lines[g31[1]].ends_with("M79"), "{p}");
    // The trip kept from #800, Z less the tool's length and wear; nothing
    // tests #5061-#5063, which hold the last trip on the classic control.
    assert!(p.contains("#802=[#5063-#2007-#2207]"), "{p}");
    assert!(!lines.iter().any(|l| l.contains("IF[") && l.contains("#506")), "{p}");
    // The result in #890, not the defaults' #100.. and #190.
    assert!(lines.contains(&"#890=#802-18") && p.contains("IF[ABS[#890]GT0.5]THEN#3000="), "{p}");
    assert!(!p.contains("#190") && !p.contains("#102="), "{p}");
}

#[test]
fn a_classic_probe_option_that_cannot_be_kept_is_refused_by_name() {
    let mut o = classic();
    o["toolInSpindle"] = json!(5);
    let e = engine::run_with(HAAS, &vf7(), STREAM, &o).expect_err("T5 in the spindle, T7 called");
    assert!(e.to_string().contains("toolInSpindle: T5 is in the spindle by hand, the stream calls T7"), "{e}");
    let mut o = classic();
    o["probeOff"] = json!("");
    let e = engine::run_with(HAAS, &vf7(), STREAM, &o).expect_err("switched on, never off");
    assert!(e.to_string().contains("needs its probe off block (probeOff)"), "{e}");
}
