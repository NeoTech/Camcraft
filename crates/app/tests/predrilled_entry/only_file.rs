//! #1449: "pre-drilled only" steps the project file to its own version,
//! so that a reader that does not know the key refuses the file instead
//! of dropping the strict choice. Provenance: our own project format.

use super::*;
use camcraft_app::project;

fn version(text: &str) -> u64 {
    serde_json::from_str::<Value>(text).expect("json")["version"].as_u64().expect("version")
}

#[test]
fn pre_drilled_only_steps_the_file_version_and_plain_pre_drilled_entry_keeps_it() {
    let (world, mut h) = world();
    create(&world, &mut h, "P1", "EM-0400-2FL", pocket(true));
    let plain = project::save_text(&world).expect("save plain");
    assert_eq!(version(&plain), u64::from(project::PROJECT_VERSION), "pre-drilled entry alone: no step");
    h.execute(&world, EditOperationParams::new(&world, "P1", only(pocket(true))).expect("edit"));
    let text = project::save_text(&world).expect("save strict");
    assert_eq!(version(&text), u64::from(project::PREDRILLED_ONLY_PROJECT_VERSION), "the strict choice steps the file");
    // This build reads its own step back, byte for byte, with the choice.
    let back = new_world();
    project::open(&back, &text).expect("open");
    assert_eq!(project::save_text(&back).expect("save again"), text, "byte-identical round trip");
    let e = model::find_by_name(&back, "P1").expect("op");
    let read = model::operation_of(&back, &e).and_then(|o| o.params.links().map(|l| l.approach.predrilled_only));
    assert_eq!(read, Some(true));
}

#[test]
fn a_reader_without_the_key_refuses_a_pre_drilled_only_file_by_its_version() {
    // The step stands above each version that a reader without the key
    // accepts: the unconditional version and the v89, v90 and v91 steps.
    const { assert!(project::PREDRILLED_ONLY_PROJECT_VERSION > project::PROJECT_VERSION) };
    const { assert!(project::PREDRILLED_ONLY_PROJECT_VERSION > project::TRUNNION_MOUNT_PROJECT_VERSION) };
    const { assert!(project::PREDRILLED_ONLY_PROJECT_VERSION > project::CONTOUR_FINISH_PROJECT_VERSION) };
    const { assert!(project::PREDRILLED_ONLY_PROJECT_VERSION > project::MODEL_GROUP_PROJECT_VERSION) };
    const { assert!(project::NEWEST_PROJECT_VERSION >= project::PREDRILLED_ONLY_PROJECT_VERSION) };
    // A reader refuses a version above its newest: a reader whose newest
    // is v91 sees this file as v92 exactly as this build sees v(newest+1).
    let (world, mut h) = world();
    create(&world, &mut h, "P1", "EM-0400-2FL", only(pocket(true)));
    let text = project::save_text(&world).expect("save");
    let mut doc: Value = serde_json::from_str(&text).expect("json");
    let future = project::NEWEST_PROJECT_VERSION + 1;
    doc["version"] = future.into();
    match project::open(&new_world(), &doc.to_string()) {
        Err(project::ProjectError::UnsupportedVersion(v)) if v == future => {}
        other => panic!("expected UnsupportedVersion({future}), got {other:?}"),
    }
}
