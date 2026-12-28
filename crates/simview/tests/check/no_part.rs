//! #9523: a run of `camcraft-sim check` with no sim job has no part model.
//! No check of the command compares the cut stock with a part, and a note
//! of each such run says so: exit code 0 does not say that the program
//! makes the part. A run with a job has the note of the job (#2588).
//!
//! Gate map: covers camcraft-simview src/check and src/viewer.rs.
//!
//! Provenance: our own fixtures.

use camcraft_simview::check::args::Args;
use camcraft_simview::check::report::Kind;
use camcraft_simview::viewer::load;

use super::{at, check, program, text, tmp, tree_mch, STOCK, TOOLS};

/// The note of a run with no job, as the report prints it.
const NO_PART: &str = "note        no part model is given, and the cut stock is NOT compared with a part: no result here says that the program makes the part or spares it";
/// The note of a run with a job.
const JOB_PART: &str = "note        the job's part model and planned toolpaths are NOT compared: no result here says that the program matches the plan or spares the part";

/// The slot program, and each input of a run that can exit 0 but the tip
/// before the first move and the word on the fixtures: `more` has them.
fn run(name: &str, more: &[&str]) -> (Option<i32>, String) {
    let nc = tmp(name, &program(""));
    let (post, mch) = (at("assets/posts/fanuc.cps"), tree_mch());
    let mut args = vec![nc.as_str(), "--post", post.as_str(), "--machine", mch.as_str(), "--stock", STOCK, "--tools", TOOLS, "--wcs", "G54=0,0,50"];
    args.extend_from_slice(more);
    let o = check(&args);
    (o.status.code(), text(&o))
}

#[test]
fn a_run_with_no_job_says_that_no_part_is_compared() {
    // The run of `check_exits_0_when_each_check_ran_and_passed`: the result
    // line and the exit code are as before.
    let (code, out) = run("part-ok.nc", &["--start", "-30,0,100", "--no-fixture"]);
    assert_eq!(code, Some(0), "{out}");
    assert!(out.contains("result: ok (each check ran and passed)"), "{out}");
    assert!(!out.contains("NOT JUDGED") && !out.contains("FAIL"), "{out}");
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(lines.iter().filter(|l| **l == NO_PART).count(), 1, "{out}");
    // The note is where the notes of a job are: after the notes of the
    // inputs, and before the first line of a check.
    let before: Vec<&str> = lines.iter().copied().take_while(|l| *l != NO_PART).collect();
    let inputs = ["note        program: ", "note        post: ", "note        machine: "];
    assert!(before.len() == inputs.len() && before.iter().zip(inputs).all(|(line, start)| line.starts_with(start)), "{out}");
    // The note of a job is not in a run with no job.
    assert!(!out.contains("the job's part model"), "{out}");
}

#[test]
fn the_note_does_not_depend_on_the_result() {
    // A first rapid through the stock is a FAIL. A run that says nothing of
    // the fixtures has a check that did not run (#9516).
    for (name, more, code) in [("part-fail.nc", &["--start", "50,0,-5", "--no-fixture"][..], 2), ("part-open.nc", &["--start", "-30,0,100"][..], 3)] {
        let (got, out) = run(name, more);
        assert_eq!(got, Some(code), "{more:?}:\n{out}");
        assert_eq!(out.lines().filter(|l| *l == NO_PART).count(), 1, "{more:?}:\n{out}");
    }
}

#[test]
fn a_run_with_a_job_has_the_note_of_the_job_and_not_this_one() {
    let (mch, dir) = (tree_mch(), super::job::job().write());
    let (code, out) = super::job::run(&dir, &program(""), &["--machine", mch.as_str(), "--wcs", "G54=0,0,50", "--start", "-30,0,100"]);
    // The run is judged: it is no refusal of the inputs.
    assert!(code != Some(1) && out.contains("\nresult: "), "{out}");
    assert_eq!(out.lines().filter(|l| *l == JOB_PART).count(), 1, "{out}");
    assert!(!out.contains("no part model is given"), "{out}");
}

#[test]
fn the_model_of_the_window_has_the_note_and_the_same_result() {
    let stated = Args { start: Some([-30.0, 0.0, 100.0]), ..super::viewer::args(&tmp("part-model.nc", &program("")), TOOLS) };
    assert!(stated.job.is_none(), "the arguments of the window tests name no job");
    let model = load(&stated).expect("the inputs are good");
    // A note judges nothing: the result and the counts are as before.
    assert_eq!((model.exit_code(), model.verdict()), (0, "result: ok (each check ran and passed)"));
    assert_eq!((model.fail_count(), model.not_judged_count()), (0, 0));
    // The window lists the findings of the model. The note is one of them,
    // and it names no check and no line of the program.
    let message = NO_PART.trim_start_matches("note").trim_start();
    let notes: Vec<_> = model.findings().iter().filter(|f| f.message == message).collect();
    assert!(matches!(notes[..], [f] if f.kind == Kind::Note && f.check.is_none() && f.lines.is_none() && f.at.is_none()), "{notes:?}");
}

#[test]
fn check_help_says_that_exit_0_is_no_word_on_the_part() {
    let o = check(&["--help"]);
    let out = text(&o);
    assert_eq!(o.status.code(), Some(0), "{out}");
    // The text of exit code 0: from its number to the number of exit code 1.
    let zero = out.split("\nEXIT:\n    0  ").nth(1).and_then(|rest| rest.split("\n    1  ").next()).unwrap_or_else(|| panic!("exit code 0 has no text:\n{out}"));
    let zero = zero.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(zero.ends_with("No check compares the cut stock with a part: exit 0 does not say that the program makes the part or spares it"), "{zero}");
    // The entry of --job says the same of the part of a job, as before.
    let help = out.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(help.contains("Exit 0 does not say that the program matches the job's planned toolpaths or spares its part: neither is compared"), "{out}");
}
