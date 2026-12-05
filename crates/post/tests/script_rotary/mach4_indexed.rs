//! #5312: the A and C at which `mach4.cps` indexes each 3+2 section are the
//! ones `kinematics::indexed_angles` gives, section after section, from the
//! same modal pose. The script declares `trunnionIndexedAngles = true`, and
//! the machine check judges its indexed sections on that pose; this suite
//! pins the two to one rule.
//!
//! Provenance: our own invented trunnion (`ac_trunnion_support`) and stream
//! fixtures. No vendor post or output consulted.
//!
//! Gate map (#5312): covers assets/posts/mach4.cps, post::kinematics::indexed,
//! post::dialect.

use crate::ac_trunnion_support::{trunnion_mch_json, TrunnionSpec};
use camcraft_post::kinematics::{indexed_angles, AcTrunnionConfig};
use camcraft_post::machine::parse_mch;
use camcraft_post::post::dialect::posts_indexed_angles;
use camcraft_post::post::trunnion_config::{ac_trunnion, TrunnionOverrides};
use camcraft_post::post::{engine, machine};
use serde_json::json;
use std::path::Path;

fn mach4() -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/posts/mach4.cps");
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// Stream A, B, C of each section in program order (deg); `None` is an
/// upright section with no rotary words. Both A branches, a tilt about Y
/// (the canonical B), C past ±180, an upright section between tilts, a
/// vertical axis with a C word (the pole), and returns to earlier poses.
const SECTIONS: [Option<[f64; 3]>; 14] = [
    Some([-45.0, 0.0, 0.0]),
    Some([0.0, 30.0, 0.0]),
    Some([0.0, -30.0, 0.0]),
    None,
    Some([20.0, 0.0, 0.0]),
    Some([-30.0, 20.0, 170.0]),
    Some([-30.0, 20.0, -170.0]),
    Some([-89.0, 0.0, 0.0]),
    Some([0.0, 0.0, 45.0]),
    Some([-60.0, 0.0, 135.0]),
    Some([0.0, 45.0, 0.0]),
    None,
    Some([-10.0, -15.0, 0.0]),
    Some([-45.0, 0.0, 0.0]),
];

fn program() -> String {
    let mut s = String::from(
        "PARAM WorkOffset G54\nPARAM ClearancePlane 50\nPARAM RetractPlane 10\nTOOL 1 \"6MM EM\"\nPARAM SpindleSpeed 8000\n",
    );
    for (i, abc) in SECTIONS.iter().enumerate() {
        let words = abc.map_or(String::new(), |[a, b, c]| {
            format!(" A {} B {} C {}", (a * 1000.0).round(), (b * 1000.0).round(), (c * 1000.0).round())
        });
        s += &format!(
            "PARAM OperationName S{i}\nPARAM ClearancePlane 50\nSECTION S{i}\nRapid X 0 Y 0 Z 30000{words}\nFeed X 10000 Y 0 Z 0 F 400000{words}\nENDSECTION\n"
        );
    }
    s
}

fn word(line: &str, letter: char) -> Option<f64> {
    line.split('(').next().unwrap_or("").split_whitespace().find_map(|t| t.strip_prefix(letter)?.parse().ok())
}

/// The modal A and C at each section's feed block, in program order.
fn posted_angles(program: &str) -> Vec<(f64, f64)> {
    let (mut a, mut c) = (f64::NAN, f64::NAN);
    let mut out = Vec::new();
    for line in program.lines() {
        a = word(line, 'A').unwrap_or(a);
        c = word(line, 'C').unwrap_or(c);
        if line.starts_with("G01 ") {
            out.push((a, c));
        }
    }
    out
}

fn expected(cfg: &AcTrunnionConfig, rollover: bool) -> Vec<Option<(f64, f64)>> {
    let mut modal = None;
    SECTIONS
        .iter()
        .map(|abc| {
            let got = indexed_angles(cfg, rollover, *abc, modal);
            if got.is_some() {
                modal = got;
            }
            got
        })
        .collect()
}

#[test]
fn mach4_declares_that_it_posts_the_shared_indexed_angles() {
    assert!(posts_indexed_angles(&mach4()).expect("mach4 loads"));
    assert!(!posts_indexed_angles("var x = 1;").expect("loads"));
}

#[test]
fn mach4_indexes_each_3plus2_section_at_the_shared_rule_s_angles() {
    let cps = mach4();
    for sign_conv in ["table_rh", "tool_rh"] {
        for (a_zero, c_zero) in [(0.0, 0.0), (5.0, -20.0)] {
            for rollover in [false, true] {
                let spec = TrunnionSpec {
                    unit: "mm",
                    rtcp: Some(false),
                    sign_conv,
                    a_zero,
                    c_zero,
                    c_rollover: rollover,
                    pivot: [0.0, 0.0, -100.0],
                    offset: [0.0, 0.0, 40.0],
                };
                let m = parse_mch(&trunnion_mch_json(&spec)).expect("trunnion parses");
                let tag = format!("{sign_conv} zeros ({a_zero}, {c_zero}) rollover {rollover}");
                let (cfg, _) = ac_trunnion(&m, &TrunnionOverrides::default()).unwrap_or_else(|e| panic!("{tag}: {e}"));
                let out = engine::run_with(&cps, &machine::mirror(&m), &program(), &json!({}))
                    .unwrap_or_else(|e| panic!("{tag}: {e}"));
                assert!(out.warnings.is_empty(), "{tag}: {:?}", out.warnings);
                let posted = posted_angles(&out.program);
                let want = expected(&cfg, rollover);
                assert_eq!(posted.len(), want.len(), "{tag}:\n{}", out.program);
                for (i, (p, w)) in posted.iter().zip(&want).enumerate() {
                    let w = w.unwrap_or_else(|| panic!("{tag}: section {i} has no shared pose, but mach4 posts {p:?}"));
                    assert!(
                        (p.0 - w.0).abs() <= 1e-3 && (p.1 - w.1).abs() <= 1e-3,
                        "{tag}: section {i} {:?}: mach4 posts A{} C{}, the shared rule gives A{} C{}\n{}",
                        SECTIONS[i],
                        p.0,
                        p.1,
                        w.0,
                        w.1,
                        out.program
                    );
                }
            }
        }
    }
}

#[test]
fn an_orientation_out_of_travel_has_no_shared_pose_and_mach4_refuses_it() {
    // A travel is [-110, 30]: a tool axis tilted 120 degrees from Z needs
    // |A| = 120 on either branch.
    let spec = TrunnionSpec {
        unit: "mm",
        rtcp: Some(false),
        sign_conv: "table_rh",
        a_zero: 0.0,
        c_zero: 0.0,
        c_rollover: false,
        pivot: [0.0; 3],
        offset: [0.0; 3],
    };
    let m = parse_mch(&trunnion_mch_json(&spec)).expect("trunnion parses");
    let (cfg, _) = ac_trunnion(&m, &TrunnionOverrides::default()).expect("config");
    assert_eq!(indexed_angles(&cfg, false, Some([-120.0, 0.0, 0.0]), None), None);
    let stream = "PARAM WorkOffset G54\nPARAM ClearancePlane 50\nTOOL 1 \"6MM EM\"\nPARAM SpindleSpeed 8000\nSECTION S\nRapid X 0 Y 0 Z 30000 A -120000 B 0 C 0\nFeed X 10000 Y 0 Z 0 F 400000 A -120000 B 0 C 0\nENDSECTION\n";
    let out = engine::run_with(&mach4(), &machine::mirror(&m), stream, &json!({}));
    let said = match out {
        Ok(o) => o.warnings.join("; "),
        Err(e) => e.to_string(),
    };
    assert!(said.contains("unreachable within trunnion travel"), "{said}");
}
