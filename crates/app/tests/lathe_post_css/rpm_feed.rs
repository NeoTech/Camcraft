//! #10281: typing a spindle speed on a turning operation (through
//! `EditOperationParams::with_spindle_rpm` or `with_params_patch`) keeps its
//! feed per revolution instead of silently changing the posted F words.
//!
//! Gate map: covers app::turn_feed (per-rev scaling & low-feed refusal),
//! app::commands::operation::edit (with_spindle_rpm),
//! app::commands::operation::params_patch::ctor (with_params_patch).

use camcraft_app::commands::EditOperationParams;
use camcraft_app::tools::Tool;
use serde_json::json;

use super::*;

fn f_words(program: &str) -> Vec<f64> {
    let mut out = Vec::new();
    for line in program.lines().filter(|l| !l.trim_start().starts_with('(')) {
        for v in line.split_whitespace().filter_map(|w| w.strip_prefix('F')?.parse().ok()) {
            if !out.contains(&v) {
                out.push(v);
            }
        }
    }
    out
}

fn op_state(world: &World, name: &str) -> (Option<f64>, Option<camcraft_app::operation::GenStamp>) {
    let op = model::find_by_name(world, name).and_then(|e| model::operation_of(world, &e)).expect("op");
    (op.spindle_rpm, op.stamp)
}

/// The exact fixture of #10281: Fanuc Lathe, 12 mm bar, insert with Vc 170
/// and 600 rpm, feed 150 mm/min and plunge feed 80 mm/min.
fn css_600() -> (World, History) {
    let tool = Tool { rpm: 600.0, ..css(None) };
    let (world, mut h) = faced(tool, Some(12000.0));
    generate(&world, &mut h);
    (world, h)
}

#[test]
fn typing_a_spindle_speed_under_and_over_keeps_the_same_f_words() {
    let (world, mut h) = css_600();
    let base = post(FANUC, &world);
    assert!(base.warnings.is_empty(), "{:?}", base.warnings);
    assert!(base.program.contains("G96 S170 M03\n"), "{}", base.program);
    let base_f = f_words(&base.program);
    assert_eq!(base_f, [0.1333, 0.25], "{}", base.program);
    let base_stamp = op_state(&world, "F1").1;
    assert!(base_stamp.is_some());

    // Over the tool's 600 rpm -> G97 S1500, same F words.
    h.execute(&world, EditOperationParams::with_spindle_rpm(&world, "F1", Some(1500.0)).expect("1500 rpm"));
    assert_eq!(feeds(&world), (375.0, 200.0));
    assert_eq!(op_state(&world, "F1"), (Some(1500.0), None), "changed feeds drop stamp");
    generate(&world, &mut h);
    let fast = post(FANUC, &world);
    assert!(fast.warnings.is_empty(), "{:?}", fast.warnings);
    assert!(fast.program.contains("G97 S1500 M03\n"), "{}", fast.program);
    assert_eq!(f_words(&fast.program), base_f, "{}", fast.program);

    // Under the tool's 600 rpm -> G97 S300, same F words (never doubled).
    h.execute(&world, EditOperationParams::with_spindle_rpm(&world, "F1", Some(300.0)).expect("300 rpm"));
    assert_eq!(feeds(&world), (75.0, 40.0));
    assert_eq!(op_state(&world, "F1"), (Some(300.0), None), "changed feeds drop stamp");
    generate(&world, &mut h);
    let slow = post(FANUC, &world);
    assert!(slow.warnings.is_empty(), "{:?}", slow.warnings);
    assert!(slow.program.contains("G97 S300 M03\n"), "{}", slow.program);
    assert_eq!(f_words(&slow.program), base_f, "{}", slow.program);

    // Undo restores 1500 rpm and its feeds/stamp; redo restores 300 rpm.
    assert!(h.undo(&world) && h.undo(&world));
    assert_eq!(op_state(&world, "F1").0, Some(1500.0));
    assert_eq!(feeds(&world), (375.0, 200.0));
    assert!(h.redo(&world));
    assert_eq!(op_state(&world, "F1").0, Some(300.0));
    assert_eq!(feeds(&world), (75.0, 40.0));

    // Clearing the override returns to G96 S170 and the original feeds/F words.
    h.execute(&world, EditOperationParams::with_spindle_rpm(&world, "F1", None).expect("clear"));
    assert_eq!(op_state(&world, "F1"), (None, None));
    assert_eq!(feeds(&world), (150.0, 80.0));
    generate(&world, &mut h);
    let back = post(FANUC, &world);
    assert!(back.warnings.is_empty(), "{:?}", back.warnings);
    assert!(back.program.contains("G96 S170 M03\n"), "{}", back.program);
    assert_eq!(f_words(&back.program), base_f, "{}", back.program);
}

#[test]
fn params_patch_spindle_rpm_scales_only_unnamed_turning_feeds() {
    let (world, mut h) = css_600();

    // Only spindle_rpm: both feeds scale.
    h.execute(&world, EditOperationParams::with_params_patch(&world, "F1", &json!({ "spindle_rpm": 300.0 })).expect("patch rpm"));
    assert_eq!(feeds(&world), (75.0, 40.0));
    assert_eq!(op_state(&world, "F1"), (Some(300.0), None));

    // spindle_rpm + explicit feed: explicit feed is honored, unnamed plunge_feed scales.
    h.execute(
        &world,
        EditOperationParams::with_params_patch(&world, "F1", &json!({ "spindle_rpm": 1500.0, "feed": 100.0 }))
            .expect("patch rpm + feed"),
    );
    assert_eq!(feeds(&world), (100.0, 200.0));

    // spindle_rpm + both explicit feeds: neither is scaled.
    h.execute(
        &world,
        EditOperationParams::with_params_patch(
            &world,
            "F1",
            &json!({ "spindle_rpm": 600.0, "feed": 150.0, "plunge_feed": 80.0 }),
        )
        .expect("patch rpm + both"),
    );
    assert_eq!(feeds(&world), (150.0, 80.0));

    // spindle_rpm + unrelated field: both unnamed feeds scale.
    h.execute(
        &world,
        EditOperationParams::with_params_patch(&world, "F1", &json!({ "spindle_rpm": 300.0, "tolerance": 0.02 }))
            .expect("patch rpm + tol"),
    );
    assert_eq!(feeds(&world), (75.0, 40.0));

    // Clear spindle_rpm with unrelated field: both unnamed feeds scale back to tool speed.
    h.execute(
        &world,
        EditOperationParams::with_params_patch(&world, "F1", &json!({ "spindle_rpm": null, "tolerance": 0.05 }))
            .expect("clear rpm + tol"),
    );
    assert_eq!(op_state(&world, "F1").0, None);
    assert_eq!(feeds(&world), (150.0, 80.0));
}

#[test]
fn typing_a_spindle_speed_that_makes_a_turning_feed_too_low_is_refused() {
    let (world, mut h) = css_600();
    h.execute(
        &world,
        EditOperationParams::with_params_patch(
            &world,
            "F1",
            &json!({ "feed": 0.6, "plunge_feed": 150.0, "spindle_rpm": 1500.0 }),
        )
        .expect("low feed"),
    );
    for low in [1.0, 20.0, 24.0] {
        let err = EditOperationParams::with_spindle_rpm(&world, "F1", Some(low)).err().expect("too low");
        assert!(err.to_string().contains("too low to write"), "S{low}: {err}");
        assert_eq!(op_state(&world, "F1").0, Some(1500.0), "S{low}");
        assert_eq!(feeds(&world), (0.6, 150.0), "S{low}");
    }
    h.execute(&world, EditOperationParams::with_spindle_rpm(&world, "F1", Some(25.0)).expect("25 rpm"));
    assert_eq!(op_state(&world, "F1").0, Some(25.0));
    assert_eq!(feeds(&world), (0.01, 2.5));
}

#[test]
fn threading_spindle_rpm_scales_plunge_feed_and_keeps_lead() {
    let (world, mut h) = faced(css(None), Some(12000.0));
    let thread_tool = catalog()
        .into_iter()
        .find(|(n, _)| *n == "TD-1732-60")
        .map(|(_, t)| Tool { rpm: 1000.0, ..t })
        .expect("threading insert");
    h.execute(&world, camcraft_app::commands::AddTool::new(&world, "TD", thread_tool).expect("add TD"));
    let thread = OpParams::Threading {
        tolerance: 0.05,
        clearance_z: Height::fixed(25.0),
        top_z: Height::fixed(16.0),
        bottom_z: Height::fixed(2.0),
        pitch: 1.5,
        depth: 0.6,
        infeed: 0.1,
        feed: 100.0,
        plunge_feed: 80.0,
        infeed_plan: Default::default(),
        hand: Default::default(),
        thread_spec: None,
        picks: Default::default(),
    };
    h.execute(&world, CreateOperation::with_spindle_rpm(&world, "T1", "TD", SrcRef::Entity("bar".into()), thread, Some(1000.0), false).expect("thread"));
    h.execute(&world, EditOperationParams::with_spindle_rpm(&world, "T1", Some(500.0)).expect("500 rpm"));
    let op = model::find_by_name(&world, "T1").and_then(|e| model::operation_of(&world, &e)).expect("T1");
    let OpParams::Threading { feed, plunge_feed, pitch, .. } = op.params else {
        panic!("expected threading");
    };
    assert_eq!((feed, plunge_feed, pitch), (100.0, 40.0, 1.5));
}
