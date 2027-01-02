//! #10259: a section with the same tool starts where the one before stopped. Its first move
//! goes up to its clearance height (else its retract height) before it goes across, whatever
//! the move is, and never down first.
//!
//! Provenance: our own synthetic CL streams.
//!
//! Gate map (#10259): covers assets/posts/centroid-mill.cps, camcraft_post::post::engine.

use crate::recorded;
use camcraft_post::cl::{ArcPlane, CycleKind, MoveKind};
use camcraft_post::post::cnc::{self, CycleRec, MoveRec, Record};
use camcraft_post::post::engine;
use serde_json::{json, Value};

fn p(name: &str, value: Value) -> Record {
    Record::Param { name: name.into(), value }
}

fn mv(kind: MoveKind, x: f64, y: f64, z: f64) -> Record {
    let feed = (kind == MoveKind::Feed).then_some(300.0);
    Record::Move(MoveRec { kind, x, y, z, feed, center: None, ccw: false, plane: ArcPlane::Xy, abc: None })
}

fn rapid(x: f64, y: f64, z: f64) -> Record {
    mv(MoveKind::Rapid, x, y, z)
}

fn feed(x: f64, y: f64, z: f64) -> Record {
    mv(MoveKind::Feed, x, y, z)
}

fn drill(x: f64, y: f64) -> Vec<Record> {
    vec![
        Record::Cycle(CycleRec { kind: CycleKind::Drill, x, y, r_z: 2.0, bottom_z: -10.0, entry_z: 0.0, peck: 0.0, dwell: 0.0, first_move: 3, feed: Some(150.0) }),
        rapid(x, y, 2.0),
        feed(x, y, -10.0),
        rapid(x, y, 2.0),
    ]
}

/// One section with tool T1: its planes, its stated start and its moves.
fn section(op: &str, planes: &[(&str, f64)], start: Option<[f64; 3]>, extra: &[Record], moves: &[Record]) -> Vec<Record> {
    let mut r = vec![p("OperationName", json!(op)), p("WorkOffset", json!(1)), p("SpindleSpeed", json!(3000.0))];
    r.extend(planes.iter().map(|(n, v)| p(n, json!(v))));
    if let Some(s) = start {
        r.extend(["StartX", "StartY", "StartZ"].iter().zip(s).map(|(n, v)| p(n, json!(v))));
    }
    r.extend_from_slice(extra);
    r.push(Record::Tool { number: 1, name: "T1".into() });
    r.push(Record::Section { begin: true });
    r.extend_from_slice(moves);
    r.push(Record::Section { begin: false });
    r
}

const PLANES: &[(&str, f64)] = &[("ClearancePlane", 60.0), ("RetractPlane", 42.0)];

/// The first section: it ends at X10 Y10 at the height `end`.
fn first(end: f64, extra: &[Record]) -> Vec<Record> {
    section("Op1", PLANES, Some([10.0, 10.0, 60.0]), extra, &[rapid(10.0, 10.0, 60.0), feed(10.0, 10.0, 40.0), rapid(10.0, 10.0, end)])
}

/// The motion blocks of the second section, up to the end of the program's own part.
fn second(recs: &[Record], opts: &Value) -> Vec<String> {
    let out = post(recs, opts);
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    blocks(&out)
}

fn post(recs: &[Record], opts: &Value) -> engine::PostOutput {
    let cps = std::fs::read_to_string(recorded::repo().join("assets/posts/centroid-mill.cps")).expect("read the post");
    let mch = std::fs::read_to_string(recorded::repo().join("assets/machines/3axis-vmc.mch")).expect("read the machine");
    let mch: Value = serde_json::from_str(&mch).expect("parse the machine");
    engine::run_with(&cps, &mch, &cnc::serialize(recs), opts).expect("the post runs")
}

fn blocks(out: &engine::PostOutput) -> Vec<String> {
    out.program
        .lines()
        .skip_while(|l| *l != "; Op2")
        .take_while(|l| !l.starts_with("G91 G28"))
        .filter(|l| ["G00", "G01", "G02", "G03", "G04", "G73", "G81", "G82", "G83", "G98", "G99", "M0", "S3", "M08"].iter().any(|w| l.starts_with(w)) || l.starts_with('X'))
        .map(|l| l.split(" F").next().unwrap_or(l).to_string())
        .collect()
}

fn job(end: f64, planes: &[(&str, f64)], start: Option<[f64; 3]>, moves: &[Record]) -> Vec<String> {
    let recs = [first(end, &[]), section("Op2", planes, start, &[], moves)].concat();
    second(&recs, &Value::Null)
}

/// The blocks without the spindle and coolant words of the preamble.
fn moves_of(lines: &[String]) -> Vec<&str> {
    lines.iter().map(String::as_str).filter(|l| !l.starts_with("S3") && *l != "M08").collect()
}

#[test]
fn a_first_rapid_goes_up_to_the_clearance_before_it_goes_across() {
    let got = job(42.0, PLANES, Some([40.0, 0.0, 42.0]), &[rapid(40.0, 0.0, 42.0), feed(40.0, 0.0, 40.0), rapid(10.0, 0.0, 42.0)]);
    // The later rapid of the section goes across at the path's own height, as before.
    assert_eq!(moves_of(&got), ["G00 Z60.", "G00 X40. Y0.", "G00 Z42.", "G01 X40. Y0. Z40.", "G00 Z42.", "G00 X10. Y0."]);
}

#[test]
fn a_section_that_ends_at_its_clearance_posts_as_before() {
    let got = job(60.0, PLANES, Some([40.0, 0.0, 42.0]), &[rapid(40.0, 0.0, 42.0)]);
    assert_eq!(moves_of(&got), ["G00 X40. Y0.", "G00 Z42."]);
}

#[test]
fn a_first_rapid_at_or_over_the_clearance_is_its_own_way_up() {
    for z in [60.0, 70.0] {
        let got = job(42.0, PLANES, Some([40.0, 0.0, z]), &[rapid(40.0, 0.0, z)]);
        assert_eq!(moves_of(&got), [format!("G00 Z{z}."), "G00 X40. Y0.".to_string()]);
    }
}

#[test]
fn a_clearance_under_the_tool_never_takes_it_down_first() {
    let low: &[(&str, f64)] = &[("ClearancePlane", 30.0)];
    let got = job(42.0, low, Some([40.0, 0.0, 20.0]), &[rapid(40.0, 0.0, 20.0)]);
    assert_eq!(moves_of(&got), ["G00 X40. Y0.", "G00 Z20."]);
}

#[test]
fn a_first_rapid_under_the_same_x_y_adds_no_lift() {
    let got = job(42.0, PLANES, Some([10.0, 10.0, 41.0]), &[rapid(10.0, 10.0, 41.0)]);
    assert_eq!(moves_of(&got), ["G00 Z41."]);
}

#[test]
fn the_retract_height_stands_in_where_no_clearance_is_stated() {
    let hop: &[(&str, f64)] = &[("RetractPlane", 50.0)];
    let got = job(42.0, hop, Some([40.0, 0.0, 45.0]), &[rapid(40.0, 0.0, 45.0)]);
    assert_eq!(moves_of(&got), ["G00 Z50.", "G00 X40. Y0.", "G00 Z45."]);
    let got = job(42.0, &[], Some([40.0, 0.0, 42.0]), &[rapid(40.0, 0.0, 42.0)]);
    assert_eq!(moves_of(&got), ["G00 X40. Y0."]);
}

#[test]
fn a_first_feed_or_arc_is_reached_from_over_the_clearance() {
    let got = job(42.0, PLANES, Some([40.0, 0.0, 42.0]), &[feed(50.0, 0.0, 40.0)]);
    assert_eq!(moves_of(&got), ["G00 Z60.", "G00 X40. Y0.", "G00 Z42.", "G01 X50. Y0. Z40."]);
    let arc = Record::Move(MoveRec { kind: MoveKind::Feed, x: 50.0, y: 0.0, z: 42.0, feed: Some(300.0), center: Some((45.0, 0.0)), ccw: true, plane: ArcPlane::Xy, abc: None });
    let got = job(42.0, PLANES, Some([40.0, 0.0, 42.0]), &[arc]);
    assert_eq!(moves_of(&got), ["G00 Z60.", "G00 X40. Y0.", "G00 Z42.", "G03 X50. Y0. Z42. I5. J0."]);
}

#[test]
fn a_first_feed_under_the_same_x_y_takes_no_rapid_down_and_a_higher_start_is_reached_first() {
    // The path starts where the tool stands, or over it in the program: no rapid goes down.
    for z in [42.0, 30.0] {
        let got = job(42.0, PLANES, Some([10.0, 10.0, z]), &[feed(20.0, 10.0, z)]);
        assert_eq!(moves_of(&got), [format!("G01 X20. Y10. Z{z}.")]);
    }
    let got = job(42.0, PLANES, Some([10.0, 10.0, 55.0]), &[feed(20.0, 10.0, 55.0)]);
    assert_eq!(moves_of(&got), ["G00 Z55.", "G01 X20. Y10. Z55."]);
}

#[test]
fn a_first_canned_cycle_goes_up_before_its_hole_is_reached() {
    let got = job(42.0, PLANES, Some([40.0, 0.0, 60.0]), &drill(40.0, 0.0));
    assert_eq!(moves_of(&got)[..2], ["G00 Z60.", "G99 G81 X40. Y0. Z-10. R2."]);
    // Over the same X Y: G99 stays, G98 returns to the height it starts from.
    let got = job(42.0, PLANES, Some([10.0, 10.0, 60.0]), &drill(10.0, 10.0));
    assert_eq!(moves_of(&got)[0], "G99 G81 X10. Y10. Z-10. R2.");
    let recs = [first(42.0, &[]), section("Op2", PLANES, Some([10.0, 10.0, 60.0]), &[], &drill(10.0, 10.0))].concat();
    let got = second(&recs, &json!({"cycleRetract": "G98"}));
    assert_eq!(moves_of(&got)[..2], ["G00 Z60.", "G98 G81 X10. Y10. Z-10. R2."]);
}

#[test]
fn a_hole_with_its_r_over_the_clearance_is_reached_at_its_r() {
    let low: &[(&str, f64)] = &[("ClearancePlane", 45.0)];
    let mut hole = drill(40.0, 0.0);
    let Record::Cycle(c) = &mut hole[0] else { panic!("a cycle") };
    c.r_z = 50.0;
    hole[1] = rapid(40.0, 0.0, 50.0);
    hole[3] = rapid(40.0, 0.0, 50.0);
    let got = job(42.0, low, Some([40.0, 0.0, 50.0]), &hole);
    assert_eq!(moves_of(&got)[..2], ["G00 Z50.", "G99 G81 X40. Y0. Z-10. R50."]);
}

#[test]
fn a_stop_and_a_new_speed_do_not_take_the_lift_away() {
    for after in ["stop", "optional-stop"] {
        let recs = [
            first(42.0, &[p("AfterOperation", json!(after))]),
            section("Op2", PLANES, Some([40.0, 0.0, 42.0]), &[p("SpindleSpeed", json!(5000.0))], &[rapid(40.0, 0.0, 42.0)]),
        ]
        .concat();
        assert_eq!(moves_of(&second(&recs, &Value::Null)), ["G00 Z60.", "G00 X40. Y0.", "G00 Z42."], "{after}");
    }
}

#[test]
fn a_rapid_goes_to_its_own_end_and_not_by_the_stated_start() {
    let got = job(42.0, PLANES, Some([20.0, 0.0, 50.0]), &[rapid(40.0, 0.0, 42.0)]);
    assert_eq!(moves_of(&got), ["G00 Z60.", "G00 X40. Y0.", "G00 Z42."]);
}

#[test]
fn only_the_first_hole_of_a_section_that_runs_on_is_lifted_to() {
    let mut moves = drill(40.0, 0.0);
    moves.extend(drill(50.0, 0.0));
    let Record::Cycle(c) = &mut moves[4] else { panic!("a cycle") };
    c.first_move = 6;
    let got = job(42.0, PLANES, Some([40.0, 0.0, 60.0]), &moves);
    assert_eq!(moves_of(&got), ["G00 Z60.", "G99 G81 X40. Y0. Z-10. R2.", "X50. Y0."]);
}

#[test]
fn after_a_home_the_tool_is_over_every_height_and_nothing_takes_it_down_first() {
    let cases: [(Vec<Record>, [&str; 2]); 2] = [
        (vec![rapid(40.0, 0.0, 42.0)], ["G00 X40. Y0.", "G00 Z42."]),
        (drill(40.0, 0.0), ["G00 X40. Y0.", "G00 Z60."]),
    ];
    for (moves, want) in cases {
        let recs = [first(42.0, &[p("AfterOperation", json!("home"))]), section("Op2", PLANES, Some([40.0, 0.0, 42.0]), &[], &moves)].concat();
        assert_eq!(moves_of(&second(&recs, &Value::Null))[..2], want);
    }
}

#[test]
fn a_path_that_starts_off_in_x_or_in_y_alone_is_gone_to() {
    for (x, y) in [(40.0, 10.0), (10.0, 0.0)] {
        let got = job(42.0, PLANES, Some([x, y, 42.0]), &[feed(x + 5.0, y, 40.0)]);
        assert_eq!(moves_of(&got)[..3], ["G00 Z60.".to_string(), format!("G00 X{x}. Y{y}."), "G00 Z42.".to_string()]);
    }
}

#[test]
fn only_the_first_rapid_of_the_section_is_lifted_for() {
    let got = job(42.0, PLANES, Some([40.0, 0.0, 42.0]), &[rapid(40.0, 0.0, 42.0), rapid(30.0, 0.0, 42.0)]);
    assert_eq!(moves_of(&got), ["G00 Z60.", "G00 X40. Y0.", "G00 Z42.", "G00 X30. Y0."]);
}

#[test]
fn a_hole_with_its_r_over_the_clearance_and_over_the_tool_is_reached_at_its_r() {
    let low: &[(&str, f64)] = &[("ClearancePlane", 45.0)];
    let mut hole = drill(40.0, 0.0);
    let Record::Cycle(c) = &mut hole[0] else { panic!("a cycle") };
    c.r_z = 50.0;
    hole[1] = rapid(40.0, 0.0, 50.0);
    hole[3] = rapid(40.0, 0.0, 50.0);
    // The tool stands over the clearance and under R.
    let got = job(47.0, low, Some([40.0, 0.0, 50.0]), &hole);
    assert_eq!(moves_of(&got)[..2], ["G00 Z50.", "G99 G81 X40. Y0. Z-10. R50."]);
}

/// The first section ends at Z-5, in the cut; the second states no height.
#[test]
fn a_first_feed_or_arc_elsewhere_with_no_height_stated_is_refused_by_name() {
    let arc = Record::Move(MoveRec { kind: MoveKind::Feed, x: 50.0, y: 0.0, z: -5.0, feed: Some(300.0), center: Some((45.0, 0.0)), ccw: true, plane: ArcPlane::Xy, abc: None });
    for (start, motion) in [([40.0, 0.0, -5.0], feed(50.0, 0.0, -5.0)), ([40.0, 10.0, -5.0], arc.clone()), ([10.0, 0.0, -5.0], feed(50.0, 0.0, -5.0))] {
        let recs = [first(-5.0, &[]), section("Op2", &[], Some(start), &[], &[motion, rapid(50.0, 0.0, 60.0)])].concat();
        let out = post(&recs, &Value::Null);
        assert!(out.warnings.iter().any(|w| w.contains("Op2") && w.contains("no clearance height stated")), "{:?}", out.warnings);
        assert_eq!(moves_of(&blocks(&out)), Vec::<&str>::new(), "no move of the refused section: {}", out.program);
    }
}

#[test]
fn with_no_height_stated_a_start_in_the_same_column_is_not_refused() {
    for (z, want) in [(-5.0, vec!["G01 X20. Y10. Z-5."]), (3.0, vec!["G00 Z3.", "G01 X20. Y10. Z3."])] {
        let got = job(-5.0, &[], Some([10.0, 10.0, z]), &[feed(20.0, 10.0, z)]);
        assert_eq!(moves_of(&got), want);
    }
}

#[test]
fn either_height_alone_takes_a_first_feed_to_its_start() {
    for name in ["ClearancePlane", "RetractPlane"] {
        let got = job(-5.0, &[(name, 60.0)], Some([40.0, 0.0, -5.0]), &[feed(50.0, 0.0, -5.0)]);
        assert_eq!(moves_of(&got), ["G00 Z60.", "G00 X40. Y0.", "G00 Z-5.", "G01 X50. Y0. Z-5."], "{name}");
    }
}
