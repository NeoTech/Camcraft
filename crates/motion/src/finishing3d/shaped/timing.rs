//! #1531 pilot: a lab-only timing of one planned level, step by step. It
//! uses the export test's jobs and meshes. The two unions read the same
//! outlines, and the test compares what they give.
//!
//! Provenance: our own test harness on synthetic parts.

use std::fs;
use std::path::Path;
use std::time::Instant;

use serde_json::Value;

use crate::geo2d::Region;
use crate::machining3d::material_above;

use super::contact::{grow, Scan, CONTACT_PAD};
use super::merge::{check_count, merge_pairs, own_regions, stages};
use super::merge_tests::{apart, length, SLACK};
use super::pilot::{list, num, read_mesh, text, FORMAT, JOBS};
use super::{LoopCount, Schedule, ShapedTool};

/// Which levels to time, as `JOB@TIP` with commas between them, for
/// example `A_coarse_R1_0.15@7.5,A_coarse_R3_0.15@7.5`. Each job must be a
/// finish job with a bull-nose tool, and each tip must be one of its
/// levels.
const LEVELS: &str = "CAMCRAFT_1531_TIME";

/// Set it to `no` to stop before the single union.
const SINGLE: &str = "CAMCRAFT_1531_TIME_SINGLE";

/// Prints how long `step` took, and returns its result. Each line is
/// printed as its step ends, so a run that is stopped keeps the ones
/// before it.
fn timed<T>(name: &str, step: impl FnOnce() -> T) -> T {
    let started = Instant::now();
    let out = step();
    println!("    {name}: {:.6} s", started.elapsed().as_secs_f64());
    out
}

fn describe(region: &Region) -> String {
    let count = LoopCount::of(region);
    let points: usize = region.loops().iter().map(|l| l.points().len()).sum();
    format!("{} outer, {} holes, area {}, {points} points", count.outer, count.holes, region.area())
}

fn time_level(dir: &Path, job: &Value, tip: f64, single: bool) {
    let tool = ShapedTool { diameter: num(job, "diameter"), corner: num(job, "corner"), flute: num(job, "flute") };
    tool.validate().unwrap();
    assert!(tool.corner > 0.0, "a flat tool has no corner scan");
    let schedule = Schedule::new(num(job, "top"), num(job, "bottom"), num(job, "stepdown")).unwrap();
    let tip = *schedule.tips().iter().find(|z| (**z - tip).abs() < 1e-9).expect("not one of the job's levels");
    let facets = read_mesh(dir, job);
    println!("{} at {tip}: {} facets", text(job, "name"), facets.len());

    let scan = timed("scan directions", || Scan::new(&tool));
    let outlines = timed("scan and hulls", || scan.outlines(&facets, tip)).unwrap();
    check_count(outlines.len()).unwrap();
    let points: usize = outlines.iter().map(|l| l.points().len()).sum();
    println!("    {} outlines, {points} points, {} merge stages", outlines.len(), stages(outlines.len()));
    let copy = outlines.clone();
    let own = timed("loop checks, each outline as its own region", || own_regions(copy)).unwrap();
    let pairs = timed("pairwise union", || merge_pairs(own)).unwrap();
    println!("    pairwise: {}", describe(&pairs));

    let overhead = timed("overhead section", || material_above(&facets, tip + tool.corner)).unwrap();
    // The planner skips the last union when either is empty.
    assert!(!pairs.is_empty() && !overhead.is_empty(), "choose a level with both regions");
    let mut grown = Region::empty();
    for (name, pad) in [("no pad", 0.0), ("padded", CONTACT_PAD)] {
        let corner = timed(&format!("corner growth, {name}"), || grow(&pairs, tool.core() + pad)).unwrap();
        let flank = timed(&format!("flank growth, {name}"), || grow(&overhead, tool.radius() + pad)).unwrap();
        grown = timed(&format!("corner and flank union, {name}"), || corner.union(&flank)).unwrap();
    }
    println!("    padded level: {}", describe(&grown));
    // Not one of the steps: these must be the planner's own steps.
    let planned = scan.parts(&facets, tip).and_then(|parts| parts.grown(CONTACT_PAD)).unwrap();
    assert_eq!(grown, planned, "the timed steps aren't the planner's");
    println!("    same region as the planner: yes");

    if !single {
        println!("    single union: not run, because {SINGLE} is no");
        return;
    }
    println!("    single union: running. The steps above are done, so it can be stopped here.");
    let one = timed("single union, with its own loop checks", || Region::union_all(outlines)).unwrap();
    println!("    single: {}", describe(&one));
    println!("    same loops and holes: {}", LoopCount::of(&pairs) == LoopCount::of(&one));
    println!("    area apart: {} over {} of boundary", (pairs.area() - one.area()).abs(), length(&one));
    let distance = timed("comparing boundaries, not a planner step", || apart(&pairs, &one));
    println!("    boundaries apart: at most {distance}, and within {SLACK} of the largest distance");
}

/// Run it in release, with the job folder and the levels set. Choose only
/// this test, because the export test fails if it has no output folder:
/// `cargo test -p camcraft-motion --release --lib shaped::timing -- --ignored --nocapture`
///
/// - The single union also checks each outline for crossings. The loop
///   checks above it do that too, and make one small union for each
///   outline as well. So the single union alone takes between its time
///   less theirs, and its time.
/// - The distance between the boundaries is a sound upper bound, apart
///   from float rounding. It doesn't show which union is closer to the
///   true outline, and it isn't a gouge depth (`merge_tests.rs` has its
///   limits).
/// - It prints times and has no time limit, so a pass only shows that the
///   steps ran and gave the planner's region. Read the output.
///
/// With no levels set, it does nothing and says so, as the export test
/// does. **Remove it, or move it out of the repo, before any pull
/// request**, because the release gate runs every ignored test of this
/// crate.
#[test]
#[ignore = "lab run for #1531: needs CAMCRAFT_1531_JOBS and CAMCRAFT_1531_TIME (release, minutes)"]
fn time_chosen_levels() {
    let Some(levels) = std::env::var_os(LEVELS) else {
        println!("nothing timed: {LEVELS} is not set");
        return;
    };
    let levels = levels.into_string().expect("the levels must be plain text");
    let dir = std::env::var_os(JOBS).unwrap_or_else(|| panic!("set {JOBS} too"));
    let dir = Path::new(&dir);
    let single = match std::env::var(SINGLE).as_deref() {
        Ok("no") => false,
        Ok("yes") | Err(std::env::VarError::NotPresent) => true,
        other => panic!("{SINGLE} must be yes or no, not {other:?}"),
    };
    let source = fs::read_to_string(dir.join("jobs.json")).unwrap();
    let jobs: Value = serde_json::from_str(&source).unwrap();
    assert_eq!(text(&jobs, "format"), FORMAT);
    for level in levels.split(',') {
        let (name, tip) = level.trim().split_once('@').unwrap_or_else(|| panic!("not JOB@TIP: {level}"));
        let tip: f64 = tip.parse().unwrap_or_else(|e| panic!("{level}: {e}"));
        let job = list(&jobs, "jobs")
            .iter()
            .find(|j| text(j, "name") == name)
            .unwrap_or_else(|| panic!("no job named {name}"));
        assert_eq!(text(job, "kind"), "finish", "{name} must be a finish job");
        time_level(dir, job, tip, single);
    }
}
