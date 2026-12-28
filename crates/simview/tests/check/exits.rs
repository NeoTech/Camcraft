//! #2586: `camcraft-sim check` exits 0 when each check ran and passed
//! (with `--start`, with a word on the fixtures: #9516, and with a post or
//! the word that the program has none: #9522), 1 for bad input (never a
//! panic) and 3 when a check did not run, with each such check named.
//! Exit 2 is pinned in `findings`.
//!
//! Gate map: covers camcraft-simview src/check and src/viewer.rs.
//!
//! Provenance: our own fixtures.

use std::process::Command;

use camcraft_simview::check::args::Args;
use camcraft_simview::check::judge;
use camcraft_simview::check::report::Kind;
use camcraft_simview::viewer::load;

use super::{at, check, program, text, tmp, tree_mch, STOCK, TOOLS};

#[test]
fn check_exits_0_when_each_check_ran_and_passed() {
    // --start gives the tip before line 8: the first rapid goes straight
    // down to Z10 in air, so each check is judged and passes. --no-fixture
    // states that nothing stands in the work area (#9516).
    let nc = tmp("all-pass.nc", &program(""));
    let (post, mch) = (at("assets/posts/fanuc.cps"), tree_mch());
    let o = check(&[
        &nc, "--post", &post, "--machine", &mch, "--stock", STOCK, "--tools", TOOLS, "--wcs", "G54=0,0,50", "--start", "-30,0,100",
        "--no-fixture",
    ]);
    let out = text(&o);
    assert_eq!(o.status.code(), Some(0), "{out}");
    for check in ["post", "stock", "holder law", "fixture law", "machine limits", "machine model"] {
        assert!(out.contains(&format!("PASS        {check}: ")), "{check} must pass:\n{out}");
    }
    assert!(!out.contains("NOT JUDGED") && !out.contains("FAIL"), "{out}");
    assert!(out.contains("result: ok (each check ran and passed)"), "{out}");
    // A run with a post has no note of a program with no post (#9522).
    assert!(!out.contains("post: none"), "{out}");
}

/// The slot program, and each input of a run that can exit 0 but the word on
/// the post and the dialect: `more` has them (#9522).
fn run_with_post(name: &str, more: &[&str]) -> (Option<i32>, String) {
    let (nc, mch) = (tmp(name, &program("")), tree_mch());
    let mut args = vec![nc.as_str(), "--machine", mch.as_str(), "--stock", STOCK, "--tools", TOOLS, "--wcs", "G54=0,0,50", "--start", "-30,0,100", "--no-fixture"];
    args.extend_from_slice(more);
    let o = check(&args);
    (o.status.code(), text(&o))
}

/// The note of a run that states that no CamCraft post wrote the program.
const NO_POST: &str = "note        post: none (--post none): the units and the work offsets of the program are NOT compared with a post";
/// The line of a run that names a dialect and says nothing of the post.
const POST_UNSTATED: &str = "NOT JUDGED  post: no post is given (--post): the units, work offsets and machine kind are not judged";
/// The start of each line that the post check writes.
const POST_LINES: [&str; 3] = ["PASS        post: ", "FAIL        post: ", "NOT JUDGED  post: "];

#[test]
fn check_exits_0_for_a_program_that_no_camcraft_post_wrote() {
    // The run of `check_exits_0_when_each_check_ran_and_passed`, with the
    // dialect by its name and the word that the program has no CamCraft post.
    for (name, more) in [("post-none.nc", ["--dialect", "fanuc", "--post", "none"]), ("post-none-first.nc", ["--post", "none", "--dialect", "fanuc"])] {
        let (code, out) = run_with_post(name, &more);
        assert_eq!(code, Some(0), "{more:?}:\n{out}");
        assert_eq!(out.lines().filter(|l| *l == NO_POST).count(), 1, "{more:?}:\n{out}");
        // Nothing was compared, so the post check has no line of its own: a PASS would say that it ran.
        assert!(!out.lines().any(|l| POST_LINES.iter().any(|start| l.starts_with(start))), "{more:?}:\n{out}");
        for check in ["stock", "holder law", "fixture law", "machine limits", "machine model"] {
            assert!(out.contains(&format!("PASS        {check}: ")), "{check} must pass:\n{out}");
        }
        assert!(!out.contains("NOT JUDGED") && !out.contains("FAIL"), "{more:?}:\n{out}");
        assert!(out.contains("result: ok (each check ran and passed)"), "{more:?}:\n{out}");
        // The dialect is the one that the run names.
        assert!(out.contains(" sections, dialect fanuc)"), "{more:?}:\n{out}");
    }
}

#[test]
fn check_exits_3_for_a_dialect_with_no_word_on_the_post() {
    let (code, out) = run_with_post("post-unstated.nc", &["--dialect", "fanuc"]);
    assert_eq!(code, Some(3), "{out}");
    let line = out.lines().find(|l| l.starts_with(POST_UNSTATED)).unwrap_or_else(|| panic!("the post check is not named as not judged:\n{out}"));
    // The line names the word that states a program with no CamCraft post.
    assert!(line.contains("--post none"), "{line}");
    // It is the one check that did not run: each other check passes.
    assert_eq!(out.lines().filter(|l| l.starts_with("NOT JUDGED")).count(), 1, "{out}");
    assert!(!out.contains("FAIL") && !out.contains("post: none"), "{out}");
    assert!(out.contains("result: NOT JUDGED (each check that did not run is named above)"), "{out}");
}

#[test]
fn check_refuses_the_word_beside_a_post_and_with_no_dialect() {
    let post = at("assets/posts/fanuc.cps");
    // The word and a post say opposite things, in each order and with a dialect also.
    for more in [&["--post", "none", "--post", post.as_str()][..], &["--post", post.as_str(), "--post", "none"], &["--dialect", "fanuc", "--post", "none", "--post", post.as_str()]] {
        let (code, out) = run_with_post("post-both.nc", more);
        assert_eq!(code, Some(1), "{more:?}:\n{out}");
        assert!(out.contains("camcraft-sim: --post none says that no CamCraft post wrote the program, and --post names one: give one of the two"), "{more:?}:\n{out}");
        assert!(!out.contains("result: "), "no check runs on such input:\n{out}");
    }
    // The word names no dialect, and no file gives one.
    let (code, out) = run_with_post("post-none-alone.nc", &["--post", "none"]);
    assert_eq!(code, Some(1), "{out}");
    assert!(out.contains("camcraft-sim: --post none names no dialect: name it (--dialect <name>)"), "{out}");
    // The word is not the name of a file: nothing tried to read a post.
    assert!(!out.contains("cannot read post") && !out.contains("result: "), "{out}");
}

#[test]
fn check_help_names_the_word_and_each_input_that_exit_0_needs() {
    let o = check(&["--help"]);
    let out = text(&o);
    assert_eq!(o.status.code(), Some(0), "{out}");
    let plain = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ");
    let help = plain(&out);
    // The word has an entry of its own, after the entry of a post file.
    assert!(out.contains("kinds served\n    --post none  no CamCraft post wrote the program (a program of other CAM software).\n"), "{out}");
    assert!(help.contains("The post check is then a note: the units and the work offsets are not compared with a post, and --dialect names the dialect."), "{out}");
    assert!(help.contains("With --dialect and no --post the post check is not judged, and the exit is not 0"), "{out}");
    // The text of exit code 0: from its number to the number of exit code 1.
    let zero = out.split("\nEXIT:\n    0  ").nth(1).and_then(|rest| rest.split("\n    1  ").next()).map(plain).unwrap_or_else(|| panic!("exit code 0 has no text:\n{out}"));
    assert_eq!(
        zero,
        "each check ran and passed. This needs --start, --machine, a --wcs for each work offset of the program, and --post (a post, or `none`). \
         With no --job it needs also --fixture or --no-fixture, and `flute=` and `holder=` for each tool of the program. \
         A check that did not run names what it needs. \
         No check compares the cut stock with a part: exit 0 does not say that the program makes the part or spares it"
    );
    // The help of the program sends the reader to this text.
    let o = Command::new(env!("CARGO_BIN_EXE_camcraft-sim")).arg("--help").output().expect("spawn");
    let out = text(&o);
    assert_eq!(o.status.code(), Some(0), "{out}");
    assert!(out.contains("    0  each check ran and passed (check: `check --help` names each input that this needs)\n"), "{out}");
}

#[test]
fn each_input_that_the_help_names_for_exit_0_is_one_that_the_run_needs() {
    // The run that exits 0, with one input taken out at a time: each run exits 3.
    let (nc, mch) = (tmp("post-needs.nc", &program("")), tree_mch());
    let whole = [
        vec!["--start", "-30,0,100"],
        vec!["--machine", mch.as_str()],
        vec!["--wcs", "G54=0,0,50"],
        vec!["--post", "none"],
        vec!["--no-fixture"],
        vec!["--tools", TOOLS],
    ];
    let run = |without: Option<usize>, tools: &str| {
        let mut args = vec![nc.as_str(), "--stock", STOCK, "--dialect", "fanuc"];
        for (i, input) in whole.iter().enumerate() {
            if Some(i) != without {
                args.extend(input.iter().copied());
            } else if input[0] == "--tools" {
                // A T map with less in it: no run goes without one.
                args.extend(["--tools", tools]);
            }
        }
        let o = check(&args);
        (o.status.code(), text(&o))
    };
    let (code, out) = run(None, TOOLS);
    assert_eq!(code, Some(0), "{out}");
    for (i, input) in whole.iter().enumerate() {
        // Each run needs a T map: the inputs that the help names are the flute and the holder of the tool.
        let maps: &[&str] = if input[0] == "--tools" { &["T1=10:holder=40x50:center-cut", "T1=10:flute=20:center-cut"] } else { &[TOOLS] };
        for tools in maps {
            let (code, out) = run(Some(i), tools);
            assert_eq!(code, Some(3), "without {input:?} ({tools}):\n{out}");
            assert!(out.contains("NOT JUDGED") && !out.contains("FAIL"), "without {input:?} ({tools}):\n{out}");
        }
    }
}

#[test]
fn the_model_of_the_window_reads_the_word_on_the_post_as_the_report_does() {
    let base = super::viewer::args(&tmp("post-model.nc", &program("")), TOOLS);
    let stated = Args { start: Some([-30.0, 0.0, 100.0]), post: None, no_post: true, dialect: Some("fanuc".to_owned()), ..base };
    let model = load(&stated).expect("the inputs are good");
    assert_eq!((model.exit_code(), model.verdict()), (0, "result: ok (each check ran and passed)"));
    let notes: Vec<_> = model.findings().iter().filter(|f| f.kind == Kind::Note && f.message.starts_with("post: ")).map(|f| f.message.as_str()).collect();
    assert_eq!(notes, [NO_POST.trim_start_matches("note").trim_start()]);
    // Without the word, the post check is the one check that did not run.
    let model = load(&Args { no_post: false, ..stated }).expect("the inputs are good");
    assert_eq!((model.exit_code(), model.fail_count(), model.not_judged_count()), (3, 0, 1));
    let unjudged: Vec<_> = model.findings().iter().filter(|f| f.kind == Kind::NotJudged).map(|f| f.check.as_deref()).collect();
    assert_eq!(unjudged, [Some("post")]);
}

#[test]
fn a_post_that_is_given_is_judged_also_with_the_word() {
    // A caller that builds the arguments in code can state the word and a
    // post. The post check then runs on the post: the word hides no check.
    let base = super::viewer::args(&tmp("post-word-and-post.nc", &program("")), TOOLS);
    assert!(base.post.is_some(), "the arguments of the window tests name a post");
    let report = judge(&Args { start: Some([-30.0, 0.0, 100.0]), no_post: true, ..base }).expect("the inputs are good");
    let out = report.text();
    assert!(out.contains("PASS        post: the units and the work offsets agree with fanuc.cps") && !out.contains("post: none"), "{out}");
    assert_eq!(report.exit_code(), 0, "{out}");
}

#[test]
fn the_word_on_the_post_is_read_with_a_sim_job_also() {
    let (mch, dir) = (tree_mch(), super::job::job().write());
    let more = ["--machine", mch.as_str(), "--wcs", "G54=0,0,50", "--start", "-30,0,100"];
    // The job does not state that T1 cuts at its centre (#7967), so the plunge
    // of the slot is not judged, with a post or with the word: the exit code
    // is 3 for that reason only.
    let (code, out) = super::job::run(&dir, &program(""), &[&more[..], &["--post", "none"][..]].concat());
    assert_eq!(code, Some(3), "{out}");
    assert_eq!(out.lines().filter(|l| *l == NO_POST).count(), 1, "{out}");
    assert!(!out.lines().any(|l| POST_LINES.iter().any(|start| l.starts_with(start))), "{out}");
    let open: Vec<&str> = out.lines().filter(|l| l.starts_with("NOT JUDGED")).collect();
    assert!(matches!(open[..], [l] if l.contains("  entry: line ")), "{out}");
    // Without the word, the post check is a second check that did not run.
    let (code, out) = super::job::run(&dir, &program(""), &more);
    assert_eq!(code, Some(3), "{out}");
    assert!(out.lines().any(|l| l.starts_with(POST_UNSTATED)) && !out.contains("post: none"), "{out}");
    assert_eq!(out.lines().filter(|l| l.starts_with("NOT JUDGED")).count(), 2, "{out}");
}

#[test]
fn check_judges_the_first_sweep_from_the_start_position() {
    let (post, mch) = (at("assets/posts/fanuc.cps"), tree_mch());
    let run = |nc: &str, start: &str| {
        let o = check(&[
            nc, "--post", &post, "--machine", &mch, "--stock", STOCK, "--tools", TOOLS, "--wcs", "G54=0,0,50", "--start", start,
        ]);
        (o.status.code(), text(&o))
    };
    // From X50 Z-5 the first rapid (line 8) to X-30 Z10 crosses the stock.
    let (code, out) = run(&tmp("start-cross.nc", &program("")), "50,0,-5");
    assert_eq!(code, Some(2), "{out}");
    assert!(out.contains("FAIL        stock: line 8: the rapid runs T1 through material"), "{out}");
    assert!(!out.contains("first move sweep"), "{out}");
    // A first move that does not state X, Y and Z in G90 has an end that
    // depends on the unknown start: --start does not apply to it.
    let refused = [
        program("").replace("G0 X-30. Y0. Z10.", "G0 Z10.\nG0 X-30. Y0."),
        program("").replace("G0 X-30. Y0. Z10.", "G91 G0 X1. Y1. Z5.\nG90 G0 X-30. Y0. Z10."),
    ];
    for (i, body) in refused.iter().enumerate() {
        let (code, out) = run(&tmp(&format!("start-refused-{i}.nc"), body), "-30,0,100");
        assert_eq!(code, Some(3), "{out}");
        assert!(
            out.contains("NOT JUDGED  first move sweep: line 8: the starting position is unknown (--start needs a first move G0 or G1 in G90"),
            "{out}"
        );
    }
}

#[test]
fn check_exits_3_for_the_first_rapid_sweep_with_an_unknown_start() {
    // A start at X-50, Y0, Z-5 would cross the stock to reach this clear endpoint.
    let nc = tmp(
        "first-rapid.nc",
        &program("").replace("G0 X-30. Y0. Z10.", "G0 X50. Y0. Z-5.\nG0 Z10.\nG0 X-30."),
    );
    let (post, mch) = (at("assets/posts/fanuc.cps"), tree_mch());
    let o = check(&[&nc, "--post", &post, "--machine", &mch, "--stock", STOCK, "--tools", TOOLS, "--wcs", "G54=0,0,50", "--no-fixture"]);
    let out = text(&o);
    assert_eq!(o.status.code(), Some(3), "{out}");
    for check in ["post", "stock", "holder law", "fixture law", "machine limits", "machine model"] {
        assert!(out.contains(&format!("PASS        {check}: ")), "{check} must pass:\n{out}");
    }
    assert_eq!(out.lines().filter(|l| l.starts_with("NOT JUDGED")).count(), 1, "{out}");
    assert!(out.contains("NOT JUDGED  first move sweep: line 8: the starting position is unknown"), "{out}");
    assert!(!out.contains("FAIL"), "{out}");
    assert!(out.contains("judged on a generated model"), "{out}");
}

#[test]
fn check_exits_3_and_names_the_missing_machine_file() {
    let nc = tmp("no-mch.nc", &program(""));
    let post = at("assets/posts/fanuc.cps");
    let o = check(&[&nc, "--post", &post, "--stock", STOCK, "--tools", TOOLS, "--wcs", "G54=0,0,50"]);
    let out = text(&o);
    assert_eq!(o.status.code(), Some(3), "{out}");
    assert!(out.contains("NOT JUDGED  machine limits: no machine file is given (--machine)"), "{out}");
    assert!(out.contains("NOT JUDGED  machine model: no machine file is given (--machine)"), "{out}");
    assert!(out.contains("PASS        stock: "), "the stock check still runs:\n{out}");
}

#[test]
fn check_exits_3_and_names_the_missing_work_offset() {
    let nc = tmp("no-wcs.nc", &program(""));
    let (post, mch) = (at("assets/posts/fanuc.cps"), tree_mch());
    let o = check(&[&nc, "--post", &post, "--machine", &mch, "--stock", STOCK, "--tools", TOOLS]);
    let out = text(&o);
    assert_eq!(o.status.code(), Some(3), "{out}");
    assert!(out.contains("NOT JUDGED  machine model: lines 8-12: no machine position is given for G54 (--wcs)"), "{out}");
    // The strokes are in program coordinates: the limits need no offset.
    assert!(out.contains("PASS        machine limits: "), "{out}");
}

#[test]
fn check_exits_3_when_the_holder_stack_is_not_stated() {
    let nc = tmp("no-holder.nc", &program(""));
    let (post, mch) = (at("assets/posts/fanuc.cps"), tree_mch());
    let o = check(&[&nc, "--post", &post, "--machine", &mch, "--stock", STOCK, "--tools", "T1=10", "--wcs", "G54=0,0,50"]);
    let out = text(&o);
    assert_eq!(o.status.code(), Some(3), "{out}");
    assert!(out.contains("NOT JUDGED  holder law: T1: the T map states no flute length and holder"), "{out}");
}

#[test]
fn check_refuses_bad_input_with_exit_1() {
    let good = tmp("good.nc", &program(""));
    let rotary = tmp("rotary.nc", &program("G0 A10.\n"));
    let (post, lathe) = (at("assets/posts/fanuc.cps"), at("assets/machines/lathe.mch"));
    let base = |nc: &str| vec![nc.to_owned(), "--post".into(), post.clone(), "--stock".into(), STOCK.into(), "--tools".into(), TOOLS.into()];
    let with = |nc: &str, more: &[&str]| {
        let mut v = base(nc);
        v.extend(more.iter().map(|s| (*s).to_owned()));
        v
    };
    let cases: Vec<(Vec<String>, &str)> = vec![
        (base("no-such-file.nc"), "cannot read"),
        (with(&rotary, &[]), "rotary axis word"),
        (with(&good, &["--machine", &lathe]), "3-axis milling programs only"),
        (with(&good, &["--machine", "no-such.mch"]), "cannot read machine"),
        (with(&good, &["--wcs", "G60=0,0,0"]), "--wcs names"),
        (with(&good, &["--start", "1,2"]), "--start needs 3 finite numbers"),
        (with(&good, &["--dialect", "nosuch"]), "--dialect"),
        (vec![good.clone(), "--post".into(), post.clone(), "--stock".into(), STOCK.into(), "--tools".into(), "T2=6".into()], "the program uses T1, and --tools does not state it"),
        (vec![good.clone(), "--stock".into(), STOCK.into(), "--tools".into(), TOOLS.into()], "name the post"),
        (vec![good.clone(), "--dialect".into(), "fanuc".into(), "--stock".into(), "1,1,1,0,0,0".into(), "--tools".into(), TOOLS.into()], "x0 < x1"),
        (vec![good.clone(), "--dialect".into(), "fanuc".into(), "--stock".into(), STOCK.into(), "--tools".into(), "tools.camtools".into()], ".camtools"),
        (vec![good.clone(), "--dialect".into(), "fanuc".into(), "--stock".into(), STOCK.into()], "--tools is required"),
        (vec![], "expected a G-code file"),
    ];
    for (args, words) in cases {
        let refs: Vec<&str> = args.iter().map(String::as_str).collect();
        let o = check(&refs);
        let err = String::from_utf8_lossy(&o.stderr);
        assert_eq!(o.status.code(), Some(1), "{args:?}: {}", text(&o));
        assert!(err.starts_with("camcraft-sim: ") && err.contains(words) && !err.contains("panicked"), "{args:?}: {err}");
    }
}
