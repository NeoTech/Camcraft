//! #2224: `camcraft-sim check --continuous-a +X|-X` states an A axis that also turns while the
//! tool moves. The line is judged on the part as short moves, each finding names it one time, and
//! what no check reads of it is named: such a program never exits 0.
//!
//! Gate map: covers camcraft-simview src/check and src/play_seed.rs.
//!
//! Provenance: our own fixtures; RS-274 / ISO 841 for the A axis.

use camcraft_gcode::IndexedA;
use camcraft_simview::check::args::Args;
use camcraft_simview::play_seed::seed;
use camcraft_simview::playback::Playback;

use super::viewer::args;
use super::{at, check, text, tmp, tree_mch, TOOLS};

/// A bar along X, with the A axis (Y0 Z0) through its middle.
const BAR: &str = "-40,-10,-10,40,10,10";

/// `body` between a rapid to X0 Y0 Z30 (line 7) and the end; its first line is line 8.
fn bar(body: &str) -> String {
    format!("%\nO0100 (TEST)\nG21\nG90 G17 G94 G54 G40 G49 G80\nT1 M6\nS8000 M3\nG0 X0. Y0. Z30.\n{body}G0 Z30.\nM5\nM30\n%\n")
}

fn run_with(name: &str, nc: &str, flags: &[&str]) -> (Option<i32>, String) {
    run_on(BAR, name, nc, flags)
}

fn run_on(stock: &str, name: &str, nc: &str, flags: &[&str]) -> (Option<i32>, String) {
    let (nc, post, mch) = (tmp(name, nc), at("assets/posts/fanuc.cps"), tree_mch());
    let mut args = vec![nc.as_str(), "--post", &post, "--machine", &mch, "--stock", stock, "--tools", TOOLS, "--wcs", "G54=0,0,50"];
    args.extend_from_slice(flags);
    let o = check(&args);
    (o.status.code(), text(&o))
}

fn run(name: &str, body: &str, sense: &str) -> (Option<i32>, String) {
    run_with(name, &bar(body), &["--continuous-a", sense, "--start", "0,0,100"])
}

fn count(out: &str, what: &str) -> usize {
    out.lines().filter(|l| l.contains(what)).count()
}

/// The groove is cut at Y4, over 100 degrees: with the wrong sense of A, or a turn about another line, the way back
/// does not lie in it.
fn groove(sense: &str) {
    let run = |name: &str, body: &str| run_on("-14,-10,-10,14,10,10", &format!("{name}-{sense}.nc"), &bar(body), &["--continuous-a", sense, "--start", "0,0,100", "--cell", "1"]);
    let groove = "G0 Y4.\nG1 Z6. F300.\nG1 A100. F600.\n";
    let (code, out) = run("groove", &format!("{groove}G0 A0.\n"));
    assert_eq!((code, count(&out, "FAIL")), (Some(3), 0), "{sense}:\n{out}");
    // Half of the way only: the rapid goes on through the metal, one finding for it.
    let (code, out) = run("half", &format!("{}G0 A100.\n", groove.replace("A100", "A50")));
    assert_eq!((code, count(&out, "FAIL        stock: line 11: the rapid runs T1 through material")), (Some(2), 1), "{sense}:\n{out}");
    assert!(out.contains("(part frame, A"), "{sense}:\n{out}");
    // The way back, 8 mm along X from the groove.
    let (code, out) = run("beside", &format!("{groove}G0 X8. A0.\n"));
    assert_eq!((code, count(&out, "FAIL        stock: line 11")), (Some(2), 1), "{sense}:\n{out}");
}

#[test]
fn a_groove_around_the_part_is_clear_for_a_rapid_and_the_metal_beside_it_is_not() {
    groove("+X");
}

#[test]
fn a_groove_around_the_part_lies_in_the_reversed_sense_too() {
    groove("-X");
}

#[test]
fn a_turn_with_a_stopped_spindle_fails_one_time() {
    let (code, out) = run("stopped.nc", "G1 Z12. F300.\nM5\nG1 X10. Z6. A60. F600.\n", "+X");
    assert_eq!((code, count(&out, "FAIL        spindle: line 10")), (Some(2), 1), "{out}");
}

#[test]
fn a_turn_with_the_holder_in_the_metal_fails_one_time() {
    // The flute is 20 mm: at Z-16 the holder is 6 mm under the top of the bar.
    let (_, out) = run("holder.nc", "G0 X-46.\nG0 Z-16.\nG1 X-30. A30. F600.\n", "+X");
    assert_eq!(count(&out, "FAIL        holder law: line 10"), 1, "{out}");
}

#[test]
fn what_no_check_reads_of_a_turning_part_is_named_and_the_exit_is_not_0() {
    let (code, out) = run("named.nc", "G1 X20. A90. F600.\nG1 X-20.\nG0 X0. A0.\n", "+X");
    assert_eq!((code, count(&out, "FAIL")), (Some(3), 0), "{out}");
    assert!(out.contains("NOT JUDGED  continuous A: lines 8-10: 2 lines with a turn of A: the feeds, the travel of A, the fixtures and the machine model"), "{out}");
    assert!(out.contains("NOT JUDGED  continuous A: line 9: 1 line with A held at an angle other than 0"), "{out}");
    assert!(out.contains("PASS        machine model: 1 moves:"), "only line 7 is at A0:\n{out}");
    // The flag alone changes nothing for a program that does not turn A.
    let flat = "G1 X20. F600.\nG1 X-20.\nG0 X0.\n";
    let (code, with) = run("flat.nc", flat, "+X");
    assert_eq!(code, Some(0), "{with}");
    let (_, without) = run_with("flat.nc", &bar(flat), &["--start", "0,0,100"]);
    assert_eq!(with, without);
}

#[test]
fn a_feed_down_with_a_turn_is_not_taken_as_a_good_entry() {
    let entry = |out: &str| out.contains("lines 9-9: a plunge at an indexed A or with a turn of A");
    let (_, out) = run("steep.nc", "G1 Z12. F300.\nG1 Z6. A10. F100.\n", "+X");
    assert!(entry(&out), "{out}");
    let (_, out) = run("ramp.nc", "G1 Z12. F300.\nG1 X30. Z6. A10. F100.\n", "+X");
    assert!(!entry(&out), "11 degrees from level:\n{out}");
    // The tool stands still beside the A axis, and the part comes up to it, or goes down.
    let (_, out) = run("rise.nc", "G0 Y-9. Z12.\nG1 A10. F100.\n", "+X");
    assert!(entry(&out), "{out}");
    let (_, out) = run("sink.nc", "G0 Y9. Z12.\nG1 A10. F100.\n", "+X");
    assert!(!entry(&out), "{out}");
}

#[test]
fn a_turning_line_is_judged_against_the_strokes_at_its_program_words_one_time() {
    // Y stroke -200..200, Z stroke -100..400. On the part, Y150 at A90 is Z150 and Z300 is Y-300.
    let (code, out) = run("inside.nc", "G0 Y150. Z300. A90.\nG0 Y0. Z30. A0.\n", "+X");
    assert_eq!((code, count(&out, "FAIL")), (Some(3), 0), "{out}");
    let (code, out) = run("outside.nc", "G0 Y250. Z60. A90.\nG0 Y0. A0.\n", "+X");
    assert_eq!(code, Some(2), "{out}");
    assert_eq!((count(&out, "machine limits: line 8:"), count(&out, "machine limits: line 9:")), (1, 1), "line 9 starts there:\n{out}");
    assert!(out.contains("the move reaches 250.000 in Y"), "{out}");
    // At a held angle too: Y-250 is Z-250 on the part.
    let (_, out) = run("held.nc", "G0 Z60. A90.\nG0 Y-250.\nG0 Y0.\nG0 A0.\n", "+X");
    assert_eq!(count(&out, "machine limits: line 9:"), 1, "{out}");
}

#[test]
fn the_f_word_of_a_turning_line_is_not_a_slide_speed() {
    // The X slide tops out at 5000 mm/min.
    let (_, out) = run("feed-turning.nc", "G1 X20. A90. F8000.\n", "+X");
    assert_eq!(count(&out, "FAIL"), 0, "{out}");
    let (_, out) = run("feed-held.nc", "G0 A90.\nG1 X20. F8000.\n", "+X");
    assert_eq!(count(&out, "machine limits: line 9: the move feeds 8000"), 1, "{out}");
}

#[test]
fn a_turn_about_another_line_than_the_stocks_is_not_judged() {
    let nc = bar("G55\nG0 X0. Y0. Z30.\nG1 X20. A90. F600.\n");
    let flags = |g55| ["--continuous-a", "+X", "--start", "0,0,100", "--wcs", g55];
    let (code, out) = run_with("g55-y.nc", &nc, &flags("G55=0,1,50"));
    assert_eq!(code, Some(3), "{out}");
    assert!(out.contains("NOT JUDGED  stock: lines 9-10 (G55): cut at A"), "{out}");
    let (_, out) = run_with("g55-x.nc", &nc, &flags("G55=5,0,50"));
    assert!(!out.contains("NOT JUDGED  stock"), "along X the line is the same:\n{out}");
    let mut a = window_args("g55-seed.nc", "G55\nG0 X0. Y0. Z30.\nG1 X20. A90. F600.\n", false);
    a.wcs.insert(2, [0.0, 1.0, 50.0]);
    let e = seed(&a).expect_err("another line");
    assert!(e.contains(": lines 9-10 (G55): cut at A"), "{e}");
}

#[test]
fn a_fixture_is_judged_on_the_moves_at_a0_of_a_program_that_turns() {
    // The fixture stands at X20..30. In the part frame line 10, at A90, goes through its place
    // (Y40 Z-5); which fixtures turn is not known, so only line 13, at A0, is a finding.
    let nc = bar("G0 X-60.\nG0 Y-5. Z-40. A90.\nG0 X25.\nG0 X-60.\nG0 Y40. Z-5. A0.\nG0 X25.\n");
    let (code, out) = run_with("fixture.nc", &nc, &["--continuous-a", "+X", "--start", "0,0,100", "--fixture", "20,35,-20,30,45,0"]);
    assert_eq!(code, Some(2), "{out}");
    let hits: Vec<&str> = out.lines().filter(|l| l.starts_with("FAIL") && l.contains("fixture")).collect();
    assert!(!hits.is_empty() && hits.iter().all(|l| l.contains("line 13") || l.contains("line 14")), "{out}");
}

#[test]
fn a_turn_from_an_unknown_position_is_not_judged_by_a_guess() {
    // The parser starts at X0 Y0 Z0, in the bar: a rapid from there is no finding.
    let nc = |first: &str| bar("").replace("G0 X0. Y0. Z30.\n", first);
    let (code, out) = run_with("unplaced.nc", &nc("G0 A90.\nG0 X0. Y0. Z30.\n"), &["--continuous-a", "+X"]);
    assert_eq!((code, count(&out, "FAIL")), (Some(3), 0), "{out}");
    assert!(out.contains("continuous A: line 7: A turns before the tool has a known position"), "{out}");
    assert!(out.contains("first move sweep: line 8"), "{out}");
    let (code, out) = run_with("first-turns.nc", &nc("G0 X0. Y3. Z30. A90.\n"), &["--continuous-a", "+X", "--start", "0,0,100"]);
    assert_eq!((code, count(&out, "FAIL")), (Some(3), 0), "{out}");
    assert!(out.contains("first move sweep: line 7"), "{out}");
    // After a G28 with no `--wcs`, a turn does not make the position known; the X, Y and Z do.
    let nc = tmp("after-g28.nc", &bar("G28 G91 Z0.\nG90 G0 A50.\nG0 X0. Y0. Z30. A90.\nG0 A0.\n"));
    let o = check(&[&nc, "--dialect", "fanuc", "--stock", BAR, "--tools", TOOLS, "--continuous-a", "+X", "--start", "0,0,100"]);
    let out = text(&o);
    assert!(out.contains("reference moves: lines 8, 9, 10:"), "{out}");
    assert_eq!(count(&out, "FAIL"), 0, "{out}");
}

#[test]
fn an_a_beside_x_names_the_flag_and_one_a_axis_is_stated() {
    let nc = bar("G1 X20. A90. F600.\n");
    for flags in [&["--indexed-a", "+X"][..], &[]] {
        let (code, out) = run_with("no-flag.nc", &nc, flags);
        assert!(code == Some(1) && out.contains("line 8") && out.contains("--continuous-a"), "{flags:?}:\n{out}");
    }
    for flags in [["--continuous-a", "+X", "--indexed-a", "+X"], ["--indexed-a", "+X", "--continuous-a", "+X"]] {
        let (code, out) = run_with("two-flags.nc", &nc, &flags);
        assert!(code == Some(1) && out.contains("two times"), "{flags:?}:\n{out}");
    }
    let (code, out) = run("bad-sense.nc", "", "Y");
    assert!(code == Some(1) && out.contains("--continuous-a needs +X or -X"), "{out}");
    let (nc, dir) = (tmp("job-flag.nc", &nc), tmp("job-flag.txt", ""));
    let out = text(&check(&[&nc, "--dialect", "fanuc", "--job", &dir, "--continuous-a", "+X"]));
    assert!(out.contains("--continuous-a is refused with --job"), "{out}");
    let help = text(&check(&["--help"]));
    assert!(help.contains("--continuous-a  as --indexed-a"), "{help}");
}

/// The arguments of the window for a program on the bar.
pub fn window_args(name: &str, body: &str, reversed: bool) -> Args {
    let mut a = args(&tmp(name, &bar(body)), TOOLS);
    a.stock = [-40.0, -10.0, -10.0, 40.0, 10.0, 10.0];
    (a.indexed_a, a.continuous_a, a.cell) = (Some(IndexedA { reversed }), true, Some(0.625));
    a
}

#[test]
fn the_playback_turns_the_part_and_keeps_the_tool_on_the_line_of_the_program() {
    for reversed in [false, true] {
        let p = Playback::new(seed(&window_args("play.nc", "G0 Y4.\nG1 X20. Z6. A90. F600.\nG1 X-20.\n", reversed)).expect("the program seeds"));
        let of = |line: usize| (0..p.lines().len()).filter(|k| p.lines()[*k] == line).collect::<Vec<_>>();
        let turning = of(9);
        assert!(turning.len() >= 90, "{}", turning.len());
        for (i, k) in turning.iter().enumerate() {
            let (n, tip) = (turning.len() as f64, p.tool_at(*k, 0.0).expect("a tool").tip);
            let u = i as f64 / n;
            let want = [20.0 * u, 4.0, 30.0 - 24.0 * u];
            assert!([tip.x - want[0], tip.y - want[1], tip.z - want[2]].iter().all(|d| d.abs() < 1e-6), "{i}: {tip:?} is not {want:?}");
            assert!((p.index_a(*k) - 90.0 * (u + 0.5 / n)).abs() < 1e-3, "{i}: A{}", p.index_a(*k));
        }
        // The part stands at A90 for the next line, turned in the stated sense.
        let k = of(10)[0];
        assert_eq!(p.index_a(k), 90.0);
        let up = p.turns()[k].to_part(camcraft_sim::geometry::Point3::new(0.0, 0.0, 1.0));
        assert!((up.y - if reversed { 1.0 } else { -1.0 }).abs() < 1e-9, "{up:?}");
    }
}

#[test]
fn a_turn_with_the_tool_still_takes_its_time_in_the_playback() {
    // Half a turn at 6 mm from the axis is 18.8 mm of path on the part.
    let mut p = Playback::new(seed(&window_args("time.nc", "G1 Z6. F300.\nG1 A180. F600.\n", false)).expect("the program seeds"));
    p.seek_line(Some(9));
    let first = p.transport.at();
    p.transport.play();
    p.transport.advance(1e-4);
    assert_eq!(p.transport.at(), first, "the playhead does not jump over the turn");
}
