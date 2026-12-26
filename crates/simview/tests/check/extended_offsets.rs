//! #9044: `camcraft-sim check` judges a program in an extended work offset (`G154 P3`,
//! `G54.1 P3`), takes its machine position from `--wcs`, and names it by its own word.
//!
//! Gate map: covers camcraft-simview src/check.
//!
//! Provenance: our own fixtures.

use super::job::{job, Job};
use super::{check, text, tmp, STOCK, TOOLS};

/// The slot of the shared fixture in two halves: X-30 to X0 in `first`, X0 to X30 in `second`.
fn two_offsets(first: &str, second: &str) -> String {
    format!(
        "%\nO0100 (TEST)\nG21\nG90 G17 G94 {first} G40 G49 G80\nT1 M6\nG43 H1\nS8000 M3\n\
G0 X-30. Y0. Z10.\nG0 Z2.\nG1 Z-2. F300.\nG1 X0. F600.\nG0 Z10.\n{second}\nG0 X0. Y0. Z10.\nG0 Z2.\n\
G1 Z-2. F300.\nG1 X30. F600.\nG0 Z10.\nM5\nM30\n%\n"
    )
}

fn run(name: &str, dialect: &str, nc: &str, flags: &[&str]) -> (Option<i32>, String) {
    let nc = tmp(name, nc);
    let mut args = vec![nc.as_str(), "--dialect", dialect, "--stock", STOCK, "--tools", TOOLS, "--start", "-30,0,100"];
    args.extend_from_slice(flags);
    let o = check(&args);
    (o.status.code(), text(&o))
}

#[test]
fn a_program_in_extended_offsets_is_judged_with_the_stated_positions() {
    for (dialect, a, b) in [("haas", "G154 P3", "G154 P4"), ("fanuc", "G54.1 P3", "G54.1 P4")] {
        let nc = two_offsets(a, b);
        let (at_a, at_b) = (format!("{a}=0,0,50"), format!("{b}=0,0,50"));
        let (code, out) = run(&format!("ext-{dialect}.nc"), dialect, &nc, &["--wcs", &at_a, "--wcs", &at_b]);
        assert_eq!(code, Some(3), "{out}");
        assert!(out.contains("PASS        stock: ") && !out.contains("no --wcs"), "{out}");

        // The second offset 30 mm lower: its rapid at Z2 is then 28 mm deep in the stock.
        let low = format!("{b}=0,0,20");
        let (code, out) = run(&format!("ext-low-{dialect}.nc"), dialect, &nc, &["--wcs", &at_a, "--wcs", &low]);
        assert_eq!(code, Some(2), "{out}");
        assert!(out.contains("FAIL        stock: "), "{out}");
    }
}

#[test]
fn an_extended_offset_with_no_position_is_named_by_its_word() {
    let nc = two_offsets("G54", "G154 P4");
    let (code, out) = run("ext-unknown.nc", "haas", &nc, &["--wcs", "G54=0,0,50"]);
    assert_eq!(code, Some(3), "{out}");
    assert!(out.lines().any(|l| l.starts_with("NOT JUDGED  stock: ") && l.contains("(G154 P4)")), "{out}");
    assert!(!out.contains("G63"), "no made-up G number:\n{out}");
}

#[test]
fn wcs_refuses_a_word_twice_a_bad_word_and_a_word_of_another_control() {
    let nc = two_offsets("G54", "G55");
    for (flags, says) in [
        (vec!["--wcs", "G154 P3=0,0,0", "--wcs", "g154p3=0,0,1"], "--wcs states G154 P3 two times"),
        (vec!["--wcs", "G154 P100=0,0,0"], "use G54 to G59, G154 P1 to P99 (Haas) or G54.1 P1 to P300 (FANUC)"),
        (vec!["--wcs", "G60=0,0,0"], "use G54 to G59"),
        (vec!["--wcs", "G54.1 P3=0,0,0"], "--wcs names G54.1 P3, and the haas dialect has no such work offset"),
    ] {
        let (code, out) = run("ext-bad.nc", "haas", &nc, &flags);
        assert_eq!(code, Some(1), "{flags:?}\n{out}");
        assert!(out.contains(says), "{flags:?}\n{out}");
    }
}

#[test]
fn a_post_with_fewer_offsets_fails_by_the_word() {
    let post = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/posts/fanuc.cps");
    let nc = tmp("ext-post.nc", &two_offsets("G54.1 P3", "G54.1 P4"));
    let o = check(&[nc.as_str(), "--post", post, "--stock", STOCK, "--tools", TOOLS]);
    let out = text(&o);
    assert!(out.contains("the program uses G54.1 P3, and ") && out.contains("posts work offsets 1..6 only"), "{out}");
}

#[test]
fn a_sim_job_at_an_extended_offset_takes_a_program_in_that_offset_only() {
    let dir = Job { offsets: vec!["G154 P3"], ..job() }.write();
    let run = |name: &str, dialect: &str, a: &str| {
        let nc = tmp(name, &two_offsets(a, a));
        text(&check(&[&nc, "--dialect", dialect, "--job", &dir, "--start", "-30,0,100"]))
    };
    let out = run("ext-job.nc", "haas", "G154 P3");
    assert!(out.contains("(G154 P3 at setup X100.000") && out.contains("PASS        stock: "), "{out}");
    let out = run("ext-job-other.nc", "haas", "G154 P4");
    assert!(out.contains("the program uses G154 P4, and the job states G154 P3 only"), "{out}");
    let out = run("ext-job-fanuc.nc", "fanuc", "G54.1 P3");
    assert!(out.contains("the program uses G54.1 P3, and the job states G154 P3 only"), "{out}");
}
