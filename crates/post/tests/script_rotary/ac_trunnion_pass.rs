//! Provenance: clean-room tests of the non-RTCP AC trunnion post pass
//! (#3590): the shared IK and G93 solvers drive `post::engine`.
//!
//! Gate map: covers post::trunnion_ik, post::trunnion_config, post::engine,
//! post::kinematics.

use crate::ac_trunnion_support::{trunnion_mch_json, TrunnionSpec};
use camcraft_post::cl::angles_to_axis;
use camcraft_post::kinematics::{forward_part, AcTrunnionConfig, MachinePose, RotaryAxisConfig, RotarySignConvention};
use camcraft_post::machine::parse_mch;
use camcraft_post::post::{engine, machine};
use serde_json::Value;

pub(crate) const PIVOT: [f64; 3] = [120.0, -40.0, -150.0];
pub(crate) const OFFSET: [f64; 3] = [0.0, 12.5, 28.0];

/// A script that opts in and writes what each motion hook reads.
pub(crate) const OPT_IN: &str = r#"
var trunnionInverseKinematics = true;
function w(t) {
  var p = properties;
  writeln(t + " X" + p.X + " Y" + p.Y + " Z" + p.Z + " A" + p.A + " C" + p.C + " FI" + p.InverseTimeFeed);
}
function onRapid() { w("R"); }
function onLinear() { w("L"); }
"#;

pub(crate) fn spec(rtcp: Option<bool>) -> TrunnionSpec<'static> {
    TrunnionSpec {
        unit: "mm", rtcp, sign_conv: "table_rh", a_zero: 0.0, c_zero: 0.0,
        c_rollover: false, pivot: PIVOT, offset: OFFSET,
    }
}

/// The trunnion as the app hands it to the engine: the machine mirror.
pub(crate) fn mirror(rtcp: Option<bool>) -> Value {
    machine::mirror(&parse_mch(&trunnion_mch_json(&spec(rtcp))).expect("trunnion parses"))
}

/// The reference geometry: the work offset sits on the C centre at home.
pub(crate) fn reference() -> AcTrunnionConfig {
    AcTrunnionConfig {
        a: RotaryAxisConfig { travel: Some((-110.0, 30.0)), ..AcTrunnionConfig::default().a },
        c: RotaryAxisConfig { travel: Some((-720.0, 720.0)), ..AcTrunnionConfig::default().c },
        a_pivot: PIVOT,
        c_offset: OFFSET,
        wcs_offset: [0.0; 3],
        work_datum: [PIVOT[0] + OFFSET[0], PIVOT[1] + OFFSET[1], PIVOT[2] + OFFSET[2]],
        sign: RotarySignConvention::TableRightHand,
        ..AcTrunnionConfig::default()
    }
}

/// Points of the stream (mm, A B C degrees).
pub(crate) const POINTS: [([f64; 3], [f64; 3]); 4] = [
    ([10.0, 5.0, 30.0], [0.0, 0.0, 0.0]),
    ([10.0, 5.0, 2.0], [0.0, 0.0, 0.0]),
    ([20.0, 5.0, 2.0], [0.0, 20.0, 0.0]),
    ([30.0, 0.0, 1.0], [-10.0, 15.0, 0.0]),
];

fn word(p: &[f64; 3], abc: &[f64; 3]) -> String {
    let m = |v: f64| (v * 1000.0).round() as i64;
    format!("X {} Y {} Z {} A {} B {} C {}", m(p[0]), m(p[1]), m(p[2]), m(abc[0]), m(abc[1]), m(abc[2]))
}

/// One simultaneous 5-axis section: a rapid, three feeds and a duplicate
/// of the last feed (zero motion).
pub(crate) fn stream(mode: &str) -> String {
    let [p0, p1, p2, p3] = POINTS;
    format!(
        "; HSMW-CNC v1\nPARAM OperationName S5\nPARAM SectionMode {mode}\nTOOL 1 BALL6\nSECTION\n\
         Rapid {}\nFeed {} F 500000\nFeed {} F 500000\nFeed {} F 500000\nFeed {} F 500000\nENDSECTION\n",
        word(&p0.0, &p0.1),
        word(&p1.0, &p1.1),
        word(&p2.0, &p2.1),
        word(&p3.0, &p3.1),
        word(&p3.0, &p3.1),
    )
}

/// One posted motion line, read back.
pub(crate) struct Line {
    pub kind: char,
    pub xyz: [f64; 3],
    pub a: f64,
    pub c: f64,
    pub fi: Option<f64>,
}

pub(crate) fn lines(program: &str) -> Vec<Line> {
    program
        .lines()
        .filter(|l| l.starts_with("R ") || l.starts_with("L "))
        .map(|l| {
            let get = |k: &str| -> Option<f64> {
                l.split_whitespace().find_map(|t| t.strip_prefix(k)).and_then(|v| v.parse().ok())
            };
            let num = |k: &str| get(k).unwrap_or_else(|| panic!("{k} in {l:?}"));
            Line {
                kind: l.chars().next().unwrap_or('?'),
                xyz: [num("X"), num("Y"), num("Z")],
                a: num("A"),
                c: num("C"),
                fi: get("FI"),
            }
        })
        .collect()
}

fn close(a: [f64; 3], b: [f64; 3], tol: f64) -> bool {
    a.iter().zip(b).all(|(x, y)| (x - y).abs() <= tol)
}

/// The posted machine pose, mapped back through the trunnion.
fn part_of(l: &Line) -> ([f64; 3], [f64; 3]) {
    let p = forward_part(&reference(), MachinePose { xyz: l.xyz, a_deg: l.a, c_deg: l.c }).expect("forward");
    (p.tip, p.axis)
}

#[test]
fn non_rtcp_ac_section_posts_precompensated_xyzac_and_g93_feeds() {
    let out = engine::run_with(OPT_IN, &mirror(Some(false)), &stream("simultaneous 5-axis"), &Value::Null)
        .expect("posts");
    let posted = lines(&out.program);
    assert!(posted.len() >= 4, "{}", out.program);
    // The first and the last pose map back to the stream's tool tip and axis.
    let (first, last) = (&posted[0], &posted[posted.len() - 1]);
    for (line, (tip, abc)) in [(first, POINTS[0]), (last, POINTS[3])] {
        let (t, a) = part_of(line);
        let axis = angles_to_axis(abc).expect("finite");
        assert!(close(t, tip, 1e-6), "tip {t:?} != {tip:?}\n{}", out.program);
        assert!(close(a, axis, 1e-9), "axis {a:?} != {axis:?}\n{}", out.program);
    }
    // The tilted end is pre-compensated: its XYZ is not the stream tip.
    assert!(!close(last.xyz, POINTS[3].0, 1e-3), "{}", out.program);
    // Every feed block carries an inverse-time F; the rapid carries none.
    assert_eq!(first.kind, 'R');
    assert!(first.fi.is_none(), "{}", out.program);
    for l in posted.iter().filter(|l| l.kind == 'L') {
        assert!(l.fi.is_some_and(|f| f > 0.0 && f.is_finite()), "{}", out.program);
    }
    // The zero-motion duplicate is not posted.
    let tail = &posted[posted.len() - 2];
    assert!(!(close(tail.xyz, last.xyz, 1e-9) && tail.a == last.a && tail.c == last.c), "{}", out.program);
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
}

#[test]
fn a_first_positioning_feed_is_kept_without_inverse_time() {
    let source = stream("simultaneous 5-axis").replacen("Rapid ", "Feed ", 1);
    let out = engine::run_with(OPT_IN, &mirror(Some(false)), &source, &Value::Null).expect("posts");
    let posted = lines(&out.program);
    assert!(posted.len() >= 2, "{}", out.program);
    let first = &posted[0];
    assert_eq!(first.kind, 'L');
    assert!(close(first.xyz, POINTS[0].0, 1e-6), "{}", out.program);
    assert!(first.fi.is_none(), "{}", out.program);
    let next = &posted[1];
    assert_eq!(next.kind, 'L');
    assert!(close(next.xyz, POINTS[1].0, 1e-6), "{}", out.program);
    assert!(next.fi.is_some_and(|f| f > 0.0 && f.is_finite()), "{}", out.program);
}
