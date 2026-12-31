//! #9651: the first motion of a deep-hole drill job is a rapid over the
//! hole on every mill and lathe post, or the post refuses with a reason.
//! The tests read the posted text. The shared fixtures (the post lists, the
//! world builders, the matrix runner) live in `support.rs`, the G-code word
//! readers and the law of #690 in `words.rs`, the Klartext row's machine
//! and job fixtures in `klartext.rs`; each file of the suite stays under
//! the 400-line law.
//!
//! A drill chain is seeded on the first hole at `clearance.max(r_z)`. With
//! the clearance at or below the R plane the seed already stands on the R
//! plane, and the chain must open with a rapid there (#690's posted-program
//! law: the first motion after the tool call is a rapid, never a feed out
//! of the tool-change position).
//!
//! The rows that carry the job of issue #9651 itself set the deep-hole
//! GROUP (#4095): the app refuses the group on a lathe machine at its
//! command door, so that chain is built by the motion generator and dumped
//! straight to the posts the issue names (`MUST_WRITE`), and one row posts
//! the same group through the app's own path at heights a user can post.
//!
//! The last row is the #9923 review fix: the native Heidenhain cycles post
//! on the qualified machine at every clearance - the opening rapid the
//! generator states at or below R is the cycle's own opening, never a
//! refusal of the hole chain.
//!
//! Provenance: our own tests over our own posts and stream format; the
//! posted-program law of #690.
//!
//! Gate map (M4.4): covers motion::drilling (the opening rapid),
//! cl::cycle, camcraft_post (every mill and lathe post), app::posting
//! (the app path and the post refusal).
//! Lane shape: seconds.

use camcraft_app::drilling::CycleChoice;
use camcraft_app::posting;
use camcraft_app::tools::Tool;

#[path = "drill_opening_rapid/support.rs"]
mod support;
#[path = "drill_opening_rapid/words.rs"]
mod words;
#[path = "drill_opening_rapid/klartext.rs"]
mod klartext;

use support::*;
use words::*;
use klartext::{post_klartext, tap_tool};

#[test]
fn the_deep_hole_with_the_clearance_at_r_opens_with_a_rapid_on_every_mill_post() {
    let world = mill_world(STOCK_TOP);
    let rows = matrix(&world, MILL_POSTS);
    assert_law(&rows);
}

#[test]
fn the_deep_hole_with_the_clearance_at_r_opens_with_a_rapid_on_every_lathe_post() {
    let world = lathe_world(STOCK_TOP);
    let rows = matrix(&world, LATHE_POSTS);
    assert_law(&rows);
}

#[test]
fn the_deep_hole_with_the_clearance_below_r_opens_with_a_rapid_on_every_post() {
    let mill = mill_world(STOCK_TOP - 5.0);
    let rows = matrix(&mill, MILL_POSTS);
    assert_law(&rows);
    let lathe = lathe_world(STOCK_TOP - 5.0);
    let rows = matrix(&lathe, LATHE_POSTS);
    assert_law(&rows);
}

#[test]
fn the_clearance_over_r_control_keeps_the_generators_own_approach() {
    let world = mill_world(STOCK_TOP + 10.0);
    let rows = matrix(&world, &["centroid-mill", "fanuc", "haas"]);
    assert_law(&rows);
    // Above R the fix must not touch the chain the generator states itself:
    // the posted program carries the tool to the clearance height and down
    // to the R plane - the real approach of this case, heights the at-R
    // programs never post. The chain itself (the first move is the
    // generator's own rapid from the clearance down to the R plane, no
    // seed rapid prepended) is pinned move for move by the motion tests in
    // crates/motion/src/drilling/tests_opening_rapid.rs.
    for (stem, row) in &rows {
        let program = match row {
            Ok((program, _)) => program,
            Err(e) => panic!("{stem}: the control post must run the job, it refused: {e}"),
        };
        assert!(
            moves_z_to(program, STOCK_TOP + 10.0),
            "{stem}: above R the posted program never carries the tool to the clearance \
             height - the generator's own approach is not kept (#9651)"
        );
        assert!(
            moves_z_to(program, STOCK_TOP),
            "{stem}: above R the posted program never carries the tool down to the R plane \
             - the generator's own approach is not kept (#9651)"
        );
    }
}

/// #9651 rework decision, point 3: the job of the issue with the deep-hole
/// group set. Every post the issue names must WRITE it - a refusal can no
/// longer turn this test green - and the job it writes must open with a
/// rapid over the hole, never a feed out of the tool-change position. On
/// `main` the chain has no opening rapid and five of the six posted a feed
/// first. Centroid mill is the exception on its first op: the generator's
/// known-position approach states a rapid there, and its feed-first
/// reading appears on the second op of a same-tool two-op job (the round-5
/// review's run, recorded in the decision file).
#[test]
fn the_deep_hole_group_job_is_written_with_a_rapid_first_by_every_post_the_issue_names() {
    let stream = issue_stream();
    assert!(
        !stream.contains("CYCLE"),
        "the dump passed a canned-cycle record to the posts; the group chain must travel as plain moves"
    );
    // One pass collects every post's verdict, so a red run on `main` names
    // each of the six instead of stopping at the first.
    let mut bad: Vec<String> = Vec::new();
    for stem in MUST_WRITE {
        match run_issue_post(stem, &stream) {
            Err(e) => bad.push(format!("{stem}: the post the issue names must write the job, it refused: {e}")),
            Ok((program, warnings)) => match first_motion(&program) {
                Some(line) if !opens_with_a_rapid(&line) => bad.push(format!(
                    "{stem}: the first motion of the group job is a feed, not a rapid (#690, #9651): \
                     {line} (warnings: {warnings:?})"
                )),
                Some(_) => {}
                None => bad.push(format!("{stem}: the post wrote no motion line:\n{program}")),
            },
        }
    }
    assert!(bad.is_empty(), "the posts the issue names must write the job with a rapid first:\n{}", bad.join("\n"));
}

/// #9651 rework decision, point 4: a job a user can post through the app's
/// own path - the group set, R 2 mm over the part's top, the clearance
/// 1 mm over it (over the stock top, so nothing is held). The post must
/// run, write its file, and open with the rapid.
#[test]
fn the_postable_grouped_deep_hole_opens_with_a_rapid_through_the_app_path() {
    let world = postable_world();
    let path = std::env::temp_dir().join(format!("camcraft_drill_9651_postable_{}.nc", std::process::id()));
    let _ = std::fs::remove_file(&path);
    let posted = posting::post_setup(&world, &path).expect("the job a user can post must post");
    assert!(path.exists(), "the posted file is written");
    let _ = std::fs::remove_file(&path);
    let line = first_motion(&posted.program).expect("the posted job carries a motion line");
    assert!(
        opens_with_a_rapid(&line),
        "the first motion of the postable group job is a feed, not a rapid (#690, #9651): {line}"
    );
}

/// #9923 review fix (round 5, both counted reviews): the native Heidenhain
/// cycles on the qualified machine - Fehlmann Picomax 55 (iTNC 530) with
/// the Heidenhain Klartext post. Every native cycle kind the post writes
/// (200 for the drill kinds, 207 for the rigid tap, 206 for the floating
/// tap) at the clearance over R (the control row), at R and below R: with
/// the clearance at or below R the chain opens with the zero-length rapid
/// the builder states at the seed, and the post consumes it as the opening
/// of the cycle. A job that posts cleanly over R never turns into the
/// refusal "the hole chain is not the motion of ..." at or below R.
#[test]
fn the_native_klartext_cycles_post_at_r_and_below_r_as_over_r() {
    // (label, cycle, tool, the dump's tool kind, the cycle word the program must write)
    type Row = (&'static str, CycleChoice, fn() -> Tool, &'static str, &'static str);
    let rows: [Row; 6] = [
        ("spot", CycleChoice::Spot, drill_tool, "drill", "CYCL DEF 200"),
        ("drill", CycleChoice::Drill, drill_tool, "drill", "CYCL DEF 200"),
        ("one-plunge peck", CycleChoice::Peck, drill_tool, "drill", "CYCL DEF 200"),
        ("one-plunge deep", CycleChoice::Deep, drill_tool, "drill", "CYCL DEF 200"),
        ("rigid tap", CycleChoice::Tap, tap_tool, "tap", "CYCL DEF 207"),
        ("floating tap", CycleChoice::FloatingTap, tap_tool, "tap", "CYCL DEF 206"),
    ];
    for (label, cycle, tool, kind, word) in rows {
        let tool = tool();
        // The control row: over R the job posts cleanly and writes its cycle.
        let over = post_klartext(cycle, &tool, kind, STOCK_TOP + 5.0)
            .unwrap_or_else(|e| panic!("{label}: the control row over R must post, it refused: {e}"));
        assert!(over.contains(word), "{label}: the control row over R never writes {word}:\n{over}");
        // At R and below R the same job: no refusal, the same cycle word.
        for clearance in [STOCK_TOP, STOCK_TOP - 5.0] {
            let under = post_klartext(cycle, &tool, kind, clearance).unwrap_or_else(|e| {
                panic!("{label} at clearance {clearance}: the post refused a job it posts cleanly over R: {e}")
            });
            assert!(
                under.contains(word),
                "{label} at clearance {clearance}: the program never writes {word}:\n{under}"
            );
        }
    }
}