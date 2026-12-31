//! #10285: a saved stream with an arc that no program can state posts no
//! block for it, says why by name, and the standalone post writes no file.
//! Provenance: the reported program words; our micrometre stream.
//! Gate map (M4.4): covers camcraft_post::post::arc_start,
//! camcraft_post::post::engine, camcraft_post::machine::check, the post
//! binary, assets/posts/fanuc.cps.

use std::process::Command;

use camcraft_post::cl::{CompSide, CompSpan, Move, MoveKind, Toolpath};
use camcraft_post::geo2d::Point2;
use camcraft_post::geometry::Point3;
use camcraft_post::machine::{Machine, MachineCheck, SourceLocation};
use camcraft_post::post::cnc;
use camcraft_post::post::engine;
use serde_json::json;

const HEAD: &str = "; HSMW-CNC v1\nPARAM StartX 11.09\nPARAM StartY 29.592\nPARAM StartZ -2.5\nPARAM SpindleSpeed 1000\nPARAM ClearancePlane 15\nTOOL 1 mill\nSECTION\n";
/// The step of the issue, on the stream's micrometres.
const HUGE: &str = "Arc CCW X 9900 Y 28401 Z -2500 F 1200000 I 211197439198536000 J -211197439198536000\n";
/// R3000 over a step of 100 mm.
const LARGE: &str = "Arc CCW X 111090 Y 29592 Z -2500 F 1200000 I 61090 J 3029175\n";

fn blocks(program: &str) -> Vec<&str> {
    program.lines().filter(|l| l.contains("G2 ") || l.contains("G3 ") || l.contains("G02") || l.contains("G03")).collect()
}

#[test]
fn the_engine_gives_no_script_an_arc_that_no_program_can_state() {
    let cps = include_str!("../../../../assets/posts/fanuc.cps");
    let machine = json!({"name": "ARC MILL", "spindleMax": 12000, "safeRetractZ": 0});
    let out = engine::run(cps, &machine, &format!("{HEAD}{HUGE}")).expect("post the stream");
    assert!(blocks(&out.program).is_empty(), "{}", out.program);
    let [why] = out.warnings.as_slice() else { panic!("one warning: {:?}", out.warnings) };
    assert!(why.starts_with("arc at record 8 refused: the radius of the arc is "), "{why}");
    assert!(why.ends_with("a program can state up to 100 m"), "{why}");
    assert!(cnc::is_refused_arc_warning(why) && !cnc::is_unknown_arc_start_warning(why), "{why}");
    let out = engine::run(cps, &machine, &format!("{HEAD}{LARGE}")).expect("post the stream");
    assert!(out.warnings.is_empty(), "R3000 is a right arc: {:?}", out.warnings);
    assert_eq!(blocks(&out.program).len(), 1, "{}", out.program);
}

#[test]
fn the_standalone_post_writes_no_program_with_the_arc_left_out() {
    let dir = tempfile::tempdir().expect("temp dir");
    let (script, input, output) = (dir.path().join("minimal.cps"), dir.path().join("input.cnc"), dir.path().join("output.nc"));
    std::fs::write(&script, "function onOpen() { writeln('%'); }\nfunction onComment() {}\nfunction onCircular() {}\n").expect("script");
    std::fs::write(&input, format!("{HEAD}{HUGE}")).expect("stream");
    let run = Command::new(env!("CARGO_BIN_EXE_post"))
        .arg("--allow-swallowed")
        .args([&script, &input, &output])
        .output()
        .expect("run post");
    let stderr = String::from_utf8_lossy(&run.stderr);
    assert!(!run.status.success() && !output.exists(), "{stderr}");
    assert!(stderr.contains("output not written: arc at record 8 refused"), "{stderr}");
}

#[test]
fn the_machine_check_names_the_operation_and_the_move() {
    let feed = |x: f64| Move::new(MoveKind::Feed, Point3::new(0.0, 0.0, 0.0), Point3::new(x, 0.0, 0.0), Some(500.0));
    let said = |m: Move| {
        let mut c = MachineCheck::default();
        let from = Some(SourceLocation::Operation("Rest"));
        c.check_path(&Machine::default(), from, &Toolpath::new(vec![m]), [0.0; 3], [false; 3], false);
        c.problems
    };
    let far = said(feed(1.7).with_arc(Point2::new(0.85, 2e14), true));
    assert_eq!(
        far,
        ["Rest: move 0 is an arc too large to state: the radius of the arc is 200000000000 m, and a program can state up to 100 m; use straight moves there"]
    );
    assert!(said(feed(100.0).with_arc(Point2::new(50.0, 2999.583), true)).is_empty(), "R3000 is a right arc");
    assert!(said(feed(100.0)).is_empty());
    let mut comp = Toolpath::new(vec![feed(1.7)]);
    let programmed = vec![feed(1.7).with_arc(Point2::new(0.85, 2e14), true)];
    comp.comps = vec![CompSpan { side: CompSide::Left, radius: 3.0, wear: false, first: 0, last: 0, programmed }];
    let mut c = MachineCheck::default();
    c.check_path(&Machine::default(), Some(SourceLocation::Operation("Rest")), &comp, [0.0; 3], [false; 3], false);
    assert_eq!(c.problems, far, "the compensated span posts in place of the walk");
}
