//! #9902: cut recipes carrying non-default Face pass options (`one_way`,
//! `direction_angle`, or `stepover_overrun`) step the recipe library version to
//! `FACE_PASS_OPTIONS_VERSION` (4) so older readers refuse the file rather than
//! silently dropping the options. Default Face recipes stay at version 1.
//! Gate map: covers camcraft_app::cut_recipe, camcraft_app::commands (ApplyCutRecipe).
//! Provenance: our own cut-recipe format and tests.

use camcraft_app::commands::{ApplyCutRecipe, CreateOperation};
use camcraft_app::cut_recipe::{self, CutRecipe};
use camcraft_app::model;
use camcraft_app::operation::{OpParams, SrcRef};
use serde_json::{Value, json};

use super::{TOOL, face_params, job};

#[test]
fn face_pass_options_step_cut_recipe_library_version_and_round_trip() {
    let (world, mut history) = job();
    // Default Face stays at version 1 and writes none of the three keys.
    let plain = CutRecipe::capture(&world, "Face1", "Plain").expect("capture");
    let plain_text = cut_recipe::to_text(std::slice::from_ref(&plain)).expect("write plain");
    let plain_doc: Value = serde_json::from_str(&plain_text).expect("json");
    assert_eq!(plain_doc["version"], json!(cut_recipe::VERSION));
    for key in ["one_way", "direction_angle", "stepover_overrun"] {
        assert!(!plain_text.contains(key), "default recipe must omit {key}: {plain_text}");
    }

    // Each non-default Face option individually steps the library to version 4 and round-trips cleanly.
    for (label, one_way, angle, overrun) in [
        ("one_way", true, 0.0, 0.0),
        ("direction_angle", false, 90.0, 0.0),
        ("stepover_overrun", false, 0.0, 2.0),
    ] {
        let mut params = face_params();
        if let OpParams::Face { picks, .. } = &mut params {
            picks.one_way = one_way;
            picks.direction_angle = angle;
            picks.stepover_overrun = overrun;
        }
        let op_name = format!("Face_{label}");
        let cmd = CreateOperation::new(&world, &op_name, TOOL, SrcRef::Stock, params).expect("create");
        history.execute(&world, cmd);
        let recipe = CutRecipe::capture(&world, &op_name, &format!("Rec_{label}")).expect("capture");
        let text = cut_recipe::to_text(std::slice::from_ref(&recipe)).expect("write");
        let doc: Value = serde_json::from_str(&text).expect("json");
        assert_eq!(
            doc["version"],
            json!(cut_recipe::FACE_PASS_OPTIONS_VERSION),
            "{label} must step recipe library to version {}: {text}",
            cut_recipe::FACE_PASS_OPTIONS_VERSION
        );
        let back = cut_recipe::parse(&text).expect("parse v4 library");
        assert_eq!(back, vec![recipe.clone()], "{label}: round-trip preserves all fields");
        let applied_name = format!("Applied_{label}");
        let apply = ApplyCutRecipe::new(&world, &back[0], &applied_name, SrcRef::Stock).expect("apply");
        history.execute(&world, apply);
        let e = model::find_by_name(&world, &applied_name).expect("applied op");
        let OpParams::Face { picks, .. } = &model::operation_of(&world, &e).expect("op").params else {
            panic!("expected Face");
        };
        assert_eq!((picks.one_way, picks.direction_angle, picks.stepover_overrun), (one_way, angle, overrun));
    }

    // Combining a #7206 spindle_rpm override (v3) with a #9902 Face option keeps v4 rather than downgrading to v3.
    let mut combined = plain;
    combined.name = "CombinedRpmAndOneWay".into();
    combined.spindle_rpm = Some(10_000.0);
    if let OpParams::Face { picks, .. } = &mut combined.params {
        picks.one_way = true;
    }
    let combined_text = cut_recipe::to_text(std::slice::from_ref(&combined)).expect("write combined");
    let combined_doc: Value = serde_json::from_str(&combined_text).expect("json");
    assert_eq!(combined_doc["version"], json!(cut_recipe::FACE_PASS_OPTIONS_VERSION));
    assert_eq!(cut_recipe::parse(&combined_text).expect("parse combined"), vec![combined]);
}
