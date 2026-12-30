//! The `okuma-osp.cps` script suite (#1964): recorded edge-case streams
//! (`recorded/streams/*.cnc`) plus dialect pins for Okuma OSP arcs, fixed
//! cycles, synchronized tapping, cutter comp, and safety refusals.
//!
//! Provenance: clean-room tests against Okuma OSP programming manual
//! citations in #1964 (P200M ME33-018-R10, E100M ME33-015-R5, U100M
//! ME33-012-R2, P300-PB ME30-004-R1, P300-AL LE37-006-R1, 5020M-ST
//! ME51-021-R4).
//!
//! Regenerate recorded goldens after an intentional change:
//! `WRITE_GOLDEN=1 cargo test -p camcraft-post --test script_goldens script_okuma_osp::`
//!
//! Gate map (#1964): covers assets/posts/okuma-osp.cps, camcraft_post::post::engine.

use crate::recorded;
use camcraft_post::cl::{ArcPlane, CompSide, CycleKind, MoveKind};
use camcraft_post::post::cnc::{self, CycleRec, MoveRec, Record};
use camcraft_post::post::engine;
use serde_json::{json, Value};

post_suite!("okuma-osp.cps");

/// #2528: machine-less cases stop on the missing safe retract alone, so the
/// full-diameter depth is recorded on a machine that states one (`vmc.mch`).
#[test]
fn drill_full_diameter_on_a_machine_posts_the_full_diameter_depth() {
    let mch = recorded::repo().join("assets/machines/vmc.mch");
    let nc = recorded::check_on_machine("okuma-osp.cps", "drill_full_diameter", &mch);
    let cycle = nc.lines().find(|l| l.contains("G73") || l.contains("G83") || l.contains("G81"));
    assert!(cycle.is_some_and(|l| l.contains("Z-12.803")), "the cycle depth is Z-12.803:\n{nc}");
}

fn okuma_cps() -> String {
    std::fs::read_to_string(recorded::repo().join("assets/posts/okuma-osp.cps")).expect("read okuma-osp.cps")
}

fn vmc() -> Value {
    serde_json::from_str(
        &std::fs::read_to_string(recorded::repo().join("assets/machines/3axis-vmc.mch")).expect("read 3axis-vmc.mch"),
    )
    .expect("parse 3axis-vmc.mch")
}

fn p(name: &str, value: Value) -> Record {
    Record::Param { name: name.into(), value }
}

fn mv(kind: MoveKind, x: f64, y: f64, z: f64, feed: Option<f64>) -> Record {
    Record::Move(MoveRec { kind, x, y, z, feed, center: None, ccw: false, plane: ArcPlane::Xy, abc: None })
}

fn arc(x: f64, y: f64, z: f64, feed: f64, center: (f64, f64), ccw: bool, plane: ArcPlane) -> Record {
    Record::Move(MoveRec {
        kind: MoveKind::Feed, x, y, z, feed: Some(feed), center: Some(center), ccw, plane, abc: None,
    })
}

fn cyc(kind: CycleKind, xy: (f64, f64), r_z: f64, bottom_z: f64, peck: f64, dwell: f64, feed: f64) -> Record {
    Record::Cycle(CycleRec {
        kind, x: xy.0, y: xy.1, r_z, bottom_z, entry_z: 0.0, peck, dwell, first_move: 1, feed: Some(feed),
    })
}

fn run(mch: &Value, recs: &[Record], opts: &Value) -> engine::PostOutput {
    engine::run_with(&okuma_cps(), mch, &cnc::serialize(recs), opts).expect("okuma-osp runs")
}

fn cut_recs(op: &str, tool: u32, feed: f64) -> Vec<Record> {
    vec![
        p("OperationName", json!(op)),
        p("ClearancePlane", json!(20.0)),
        p("RetractPlane", json!(10.0)),
        p("SpindleSpeed", json!(4000.0)),
        Record::Tool { number: tool, name: "10MM END MILL".into() },
        Record::Section { begin: true },
        mv(MoveKind::Rapid, 10.0, 20.0, 10.0, None),
        mv(MoveKind::Feed, 40.0, 20.0, -2.0, Some(feed)),
        Record::Section { begin: false },
    ]
}

#[test]
fn okuma_arcs_ijk_all_planes_helix_and_refusals() {
    let recs = vec![
        p("OperationName", json!("Arcs")),
        p("ClearancePlane", json!(20.0)),
        p("SpindleSpeed", json!(6000.0)),
        Record::Tool { number: 1, name: "FLAT 6MM".into() },
        Record::Section { begin: true },
        mv(MoveKind::Rapid, 10.0, 0.0, 5.0, None),
        arc(0.0, 10.0, 5.0, 500.0, (0.0, 0.0), true, ArcPlane::Xy),
        arc(10.0, 10.0, -5.0, 400.0, (10.0, 5.0), false, ArcPlane::Xz),
        arc(10.0, 20.0, 5.0, 400.0, (20.0, -5.0), true, ArcPlane::Yz),
        arc(0.0, 20.0, 3.0, 400.0, (5.0, 20.0), false, ArcPlane::Xy),
        Record::Section { begin: false },
    ];
    let out = run(&vmc(), &recs, &Value::Null);
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    assert!(out.program.contains("G03 X0. Y10. I-10. J0. F500."), "G17 I/J:\n{}", out.program);
    assert!(out.program.contains("G18 G02 X10. Z-5. I10. K0. F400."), "G18 I/K:\n{}", out.program);
    assert!(out.program.contains("G19 G03 Y20. Z5. J10. K0. F400."), "G19 J/K:\n{}", out.program);
    assert!(out.program.contains("G17 G02 X0. Y20. Z3. I-5. J0. F400."), "XY helix:\n{}", out.program);
    for line in out.program.lines().filter(|l| l.contains("G02") || l.contains("G03")) {
        assert!(!line.split_whitespace().any(|w| w.starts_with('R')), "must not write R arcs: {line}");
    }

    let no_helix = run(&vmc(), &recs, &json!({ "helicalMode": "refuse" }));
    assert!(no_helix.warnings.iter().any(|w| w.contains("helical interpolation is disabled")), "{:?}", no_helix.warnings);

    let full_helix = vec![
        p("OperationName", json!("FullHelix")),
        p("ClearancePlane", json!(20.0)),
        p("SpindleSpeed", json!(4000.0)),
        Record::Tool { number: 1, name: "T1".into() },
        Record::Section { begin: true },
        mv(MoveKind::Rapid, 10.0, 0.0, 5.0, None),
        arc(10.0, 0.0, 3.0, 400.0, (0.0, 0.0), true, ArcPlane::Xy),
        Record::Section { begin: false },
    ];
    let fh = run(&vmc(), &full_helix, &Value::Null);
    assert!(fh.warnings.iter().any(|w| w.contains("360 degrees")), "{:?}", fh.warnings);

    let bad_arc = vec![
        p("OperationName", json!("BadArc")),
        p("ClearancePlane", json!(20.0)),
        p("SpindleSpeed", json!(4000.0)),
        Record::Tool { number: 1, name: "T1".into() },
        Record::Section { begin: true },
        mv(MoveKind::Rapid, 10.0, 0.0, 5.0, None),
        arc(0.0, 12.0, 5.0, 400.0, (0.0, 0.0), true, ArcPlane::Xy),
        Record::Section { begin: false },
    ];
    let ba = run(&vmc(), &bad_arc, &Value::Null);
    assert!(ba.warnings.iter().any(|w| w.contains("arc tolerance")), "{:?}", ba.warnings);
}

#[test]
fn okuma_cycles_g71_m53_m54_dwell_g80_spindle_restart_and_g284_g274_tapping() {
    let recs = vec![
        p("OperationName", json!("Cycles")),
        p("ClearancePlane", json!(15.0)),
        p("RetractPlane", json!(5.0)),
        p("SpindleSpeed", json!(1000.0)),
        Record::Tool { number: 2, name: "DRILL".into() },
        Record::Section { begin: true },
        mv(MoveKind::Rapid, 10.0, 10.0, 15.0, None),
        cyc(CycleKind::Drill, (10.0, 10.0), 2.0, -10.0, 0.0, 0.0, 200.0),
        cyc(CycleKind::Drill, (20.0, 10.0), 2.0, -10.0, 0.0, 0.0, 200.0),
        cyc(CycleKind::Drill, (30.0, 10.0), 2.0, -10.0, 0.0, 0.5, 200.0),
        cyc(CycleKind::Peck, (40.0, 10.0), 2.0, -15.0, 3.0, 0.0, 180.0),
        cyc(CycleKind::Deep, (50.0, 10.0), 2.0, -20.0, 4.0, 0.0, 150.0),
        cyc(CycleKind::Ream, (60.0, 10.0), 2.0, -12.0, 0.0, 0.0, 120.0),
        cyc(CycleKind::Bore, (70.0, 10.0), 2.0, -12.0, 0.0, 0.0, 100.0),
        cyc(CycleKind::BackBore, (80.0, 10.0), 2.0, -12.0, 0.0, 0.25, 100.0),
        Record::Section { begin: false },
    ];
    let out = run(&vmc(), &recs, &Value::Null);
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    assert!(out.program.contains("G00 Z2.\nG71 Z15.\nG81 X10. Y10. Z-10. R2. F200. M53\nX20. Y10.\n"), "{}", out.program);
    assert!(out.program.contains("G80\nG00 X30. Y10.\nG00 Z2.\nS1000 M03\nG71 Z15.\nG82 X30. Y10. Z-10. R2. P0.5 F200. M53"), "{}", out.program);
    assert!(out.program.contains("G73 X40. Y10. Z-15. R2. Q3. F180. M53"), "{}", out.program);
    assert!(out.program.contains("G83 X50. Y10. Z-20. R2. Q4. F150. M53"), "{}", out.program);
    assert!(out.program.contains("G85 X60. Y10. Z-12. R2. F120. M53"), "{}", out.program);
    assert!(out.program.contains("G86 X70. Y10. Z-12. R2. F100. M53"), "{}", out.program);
    assert!(out.program.contains("G89 X80. Y10. Z-12. R2. P0.25 F100. M53"), "{}", out.program);
    assert!(out.program.contains("G80\nM54\n"), "{}", out.program);

    let m54 = run(&vmc(), &recs, &json!({ "cycleReturn": "M54" }));
    assert!(
        m54.warnings.is_empty()
            && m54.program.contains("G81 X10. Y10. Z-10. R2. F200. M54\nG80\nG00 Z5.\nG00 X20. Y10.\nG00 Z2.\nS1000 M03\nG81 X20. Y10. Z-10. R2. F200. M54"),
        "{:?}\n{}",
        m54.warnings,
        m54.program
    );

    // #994/#1028 hop law: cut buried below R before a cycle must lift to RetractPlane first.
    let cut_then_cyc = vec![
        p("OperationName", json!("CutToCycle")),
        p("ClearancePlane", json!(15.0)),
        p("RetractPlane", json!(5.0)),
        p("SpindleSpeed", json!(3000.0)),
        Record::Tool { number: 2, name: "MILL".into() },
        Record::Section { begin: true },
        mv(MoveKind::Rapid, 10.0, 10.0, 15.0, None),
        mv(MoveKind::Feed, 20.0, 10.0, -6.0, Some(400.0)),
        Record::Cycle(CycleRec {
            kind: CycleKind::Drill, x: 40.0, y: 30.0, r_z: -2.0, bottom_z: -12.0,
            entry_z: 0.0, peck: 0.0, dwell: 0.0, first_move: 2, feed: Some(150.0),
        }),
        Record::Section { begin: false },
    ];
    let ctc = run(&vmc(), &cut_then_cyc, &Value::Null);
    assert!(
        ctc.warnings.is_empty() && ctc.program.contains("G01 X20. Y10. Z-6. F400.\nG00 Z5.\nG00 X40. Y30.\nG00 Z-2.\nG71 Z15.\nG81 X40. Y30."),
        "{:?}\n{}",
        ctc.warnings,
        ctc.program
    );

    // #1028: back-to-back holes without RetractPlane refused by name under M54.
    let no_hop = vec![
        p("OperationName", json!("NoHop")),
        p("ClearancePlane", json!(15.0)),
        p("SpindleSpeed", json!(1000.0)),
        Record::Tool { number: 2, name: "DRILL".into() },
        Record::Section { begin: true },
        mv(MoveKind::Rapid, 10.0, 10.0, 2.0, None),
        cyc(CycleKind::Drill, (10.0, 10.0), 2.0, -10.0, 0.0, 0.0, 200.0),
        cyc(CycleKind::Drill, (20.0, 10.0), 2.0, -10.0, 0.0, 0.0, 200.0),
        Record::Section { begin: false },
    ];
    let nh = run(&vmc(), &no_hop, &json!({ "cycleReturn": "M54" }));
    assert!(nh.warnings.iter().any(|w| w.contains("RetractPlane")), "{:?}", nh.warnings);

    // #2360: BackBore with zero dwell maps to G85 (never bare G89 without P).
    let bb0 = vec![
        p("OperationName", json!("BB0")),
        p("ClearancePlane", json!(15.0)),
        p("SpindleSpeed", json!(1000.0)),
        Record::Tool { number: 2, name: "BORE".into() },
        Record::Section { begin: true },
        mv(MoveKind::Rapid, 10.0, 10.0, 2.0, None),
        cyc(CycleKind::BackBore, (10.0, 10.0), 2.0, -10.0, 0.0, 0.0, 100.0),
        Record::Section { begin: false },
    ];
    let bbo = run(&vmc(), &bb0, &Value::Null);
    assert!(bbo.warnings.is_empty() && bbo.program.contains("G85 X10. Y10.") && !bbo.program.contains("G89"), "{:?}\n{}", bbo.warnings, bbo.program);

    // P200M p. 139: G86 bore restarts M03 CW, so reverse spindle (M04) is refused.
    let g86_rev = vec![
        p("OperationName", json!("BoreRev")),
        p("MillSpindle", json!("reverse")),
        p("ClearancePlane", json!(15.0)),
        p("SpindleSpeed", json!(1000.0)),
        Record::Tool { number: 2, name: "LH BORE".into() },
        Record::Section { begin: true },
        mv(MoveKind::Rapid, 10.0, 10.0, 2.0, None),
        cyc(CycleKind::Bore, (10.0, 10.0), 2.0, -10.0, 0.0, 0.0, 100.0),
        Record::Section { begin: false },
    ];
    let gr = run(&vmc(), &g86_rev, &Value::Null);
    assert!(gr.warnings.iter().any(|w| w.contains("G86") && w.contains("reverse spindle")), "{:?}", gr.warnings);
    assert!(!gr.program.contains("G86"), "refused G86 must not post:\n{}", gr.program);

    let tap_rh = vec![
        p("OperationName", json!("TapRH")),
        p("ClearancePlane", json!(15.0)),
        p("SpindleSpeed", json!(500.0)),
        Record::Tool { number: 5, name: "M6X1 TAP".into() },
        Record::Section { begin: true },
        mv(MoveKind::Rapid, 10.0, 10.0, 15.0, None),
        cyc(CycleKind::Tap, (10.0, 10.0), 2.0, -10.0, 0.0, 0.0, 500.0),
        Record::Section { begin: false },
    ];
    let rh94 = run(&vmc(), &tap_rh, &Value::Null);
    assert!(rh94.warnings.is_empty() && rh94.program.contains("S500 M03") && rh94.program.contains("G284 X10. Y10. Z-10. R2. F500. M53"), "{}", rh94.program);

    let rh95 = run(&vmc(), &tap_rh, &json!({ "tapFeedMode": "G95" }));
    assert!(rh95.warnings.is_empty() && rh95.program.contains("G95\nG71 Z15.\nG284 X10. Y10. Z-10. R2. F1. M53") && rh95.program.contains("G80\nG94\n"), "{}", rh95.program);

    let tap_lh = vec![
        p("OperationName", json!("TapLH")),
        p("TapHand", json!("left")),
        p("ClearancePlane", json!(15.0)),
        p("SpindleSpeed", json!(500.0)),
        Record::Tool { number: 6, name: "M6X1 LH TAP".into() },
        Record::Section { begin: true },
        mv(MoveKind::Rapid, 10.0, 10.0, 15.0, None),
        cyc(CycleKind::Tap, (10.0, 10.0), 2.0, -10.0, 0.0, 0.0, 500.0),
        Record::Section { begin: false },
    ];
    let lh = run(&vmc(), &tap_lh, &Value::Null);
    assert!(lh.warnings.is_empty() && lh.program.contains("S500 M04") && lh.program.contains("G274 X10. Y10. Z-10. R2. F500. M53"), "{}", lh.program);

    let mut no_rt = vmc();
    no_rt["rigidTapping"] = json!(false);
    let rt_ref = run(&no_rt, &tap_rh, &Value::Null);
    assert!(rt_ref.warnings.iter().any(|w| w.contains("rigid_tapping: false")), "{:?}", rt_ref.warnings);
}

#[test]
fn okuma_refusals_probing_p500_rotary_feed_dwell_tool_and_comp() {
    let mut probe_tool = cut_recs("ProbeOp", 9, 300.0);
    probe_tool.insert(1, p("ToolKind", json!("touch probe")));
    let pt = run(&vmc(), &probe_tool, &Value::Null);
    assert!(pt.warnings.iter().any(|w| w.contains("probing operations are not supported")), "{:?}", pt.warnings);

    let mut p500 = vmc();
    p500["controller"] = json!({ "identity": { "model": "OSP-P500M", "nc_software": "1.0" } });
    let p5 = run(&p500, &cut_recs("P500", 1, 500.0), &Value::Null);
    assert!(p5.warnings.iter().any(|w| w.contains("OSP-P500")), "{:?}", p5.warnings);

    let rot = vec![
        p("OperationName", json!("Rot")),
        p("ClearancePlane", json!(20.0)),
        p("SpindleSpeed", json!(4000.0)),
        Record::Tool { number: 1, name: "T1".into() },
        Record::Section { begin: true },
        Record::Move(MoveRec {
            kind: MoveKind::Rapid, x: 0.0, y: 0.0, z: 20.0, feed: None,
            center: None, ccw: false, plane: ArcPlane::Xy, abc: Some([0.0, 90.0, 0.0]),
        }),
        Record::Section { begin: false },
    ];
    let r_out = run(&vmc(), &rot, &Value::Null);
    assert!(r_out.warnings.iter().any(|w| w.contains("rotary, tilted, or multi-axis")), "{:?}", r_out.warnings);

    let m_safe = json!({ "safeRetractZ": 0.0 });
    let slow = run(&m_safe, &cut_recs("Slow", 1, 0.05), &Value::Null);
    assert!(slow.warnings.iter().any(|w| w.contains("0.1-24000.0")), "{:?}", slow.warnings);
    let fast = run(&m_safe, &cut_recs("Fast", 1, 25000.0), &Value::Null);
    assert!(fast.warnings.iter().any(|w| w.contains("0.1-24000.0")), "{:?}", fast.warnings);

    let big_dwell = vec![
        p("OperationName", json!("BigDwell")),
        p("ClearancePlane", json!(15.0)),
        p("SpindleSpeed", json!(1000.0)),
        Record::Tool { number: 1, name: "DRILL".into() },
        Record::Section { begin: true },
        mv(MoveKind::Rapid, 10.0, 10.0, 15.0, None),
        cyc(CycleKind::Drill, (10.0, 10.0), 2.0, -5.0, 0.0, 100000.0, 100.0),
        Record::Section { begin: false },
    ];
    let dw = run(&vmc(), &big_dwell, &Value::Null);
    assert!(dw.warnings.iter().any(|w| w.contains("99999.999")), "{:?}", dw.warnings);

    let h51 = run(&vmc(), &cut_recs("H51", 51, 500.0), &json!({ "control": "e100m" }));
    assert!(h51.warnings.iter().any(|w| w.contains("OSP-E100M") && w.contains("50")), "{:?}", h51.warnings);
    let t10000 = run(&vmc(), &cut_recs("T10000", 10000, 500.0), &Value::Null);
    assert!(t10000.warnings.iter().any(|w| w.contains("1-9999")), "{:?}", t10000.warnings);

    let comp_ok = vec![
        p("OperationName", json!("Comp")),
        p("ClearancePlane", json!(20.0)),
        p("SpindleSpeed", json!(4000.0)),
        Record::Tool { number: 2, name: "FLAT 6MM".into() },
        Record::Section { begin: true },
        mv(MoveKind::Rapid, 0.0, 0.0, 5.0, None),
        Record::Comp { side: Some(CompSide::Left), radius_mm: 3.0, wear: false },
        mv(MoveKind::Feed, 10.0, 0.0, -1.0, Some(400.0)),
        mv(MoveKind::Feed, 10.0, 20.0, -1.0, Some(400.0)),
        Record::Comp { side: None, radius_mm: 0.0, wear: false },
        mv(MoveKind::Feed, 0.0, 20.0, -1.0, Some(400.0)),
        Record::Section { begin: false },
    ];
    let cok = run(&vmc(), &comp_ok, &Value::Null);
    assert!(cok.warnings.is_empty() && cok.program.contains("G01 G41 X10. Y0. Z-1. D2 F400.") && cok.program.contains("G01 G40 X0. Y20. Z-1. F400."), "{:?}\n{}", cok.warnings, cok.program);

    let mid_wcs = vec![
        p("OperationName", json!("MidWcs")),
        p("WorkOffset", json!(1)),
        p("ClearancePlane", json!(20.0)),
        p("SpindleSpeed", json!(4000.0)),
        Record::Tool { number: 1, name: "T1".into() },
        Record::Section { begin: true },
        mv(MoveKind::Rapid, 10.0, 10.0, 20.0, None),
        p("WorkOffset", json!(2)),
        mv(MoveKind::Feed, 20.0, 10.0, -1.0, Some(300.0)),
        Record::Section { begin: false },
    ];
    let mw = run(&vmc(), &mid_wcs, &Value::Null);
    assert!(mw.warnings.iter().any(|w| w.contains("open section")), "{:?}", mw.warnings);
    assert!(!mw.program.contains("G01 X20."), "refused mid-section offset change must not cut:\n{}", mw.program);
}
