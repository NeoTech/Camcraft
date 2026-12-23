//! The taper tip forms on file (split from `project_roundtrip.rs`, **400-line files**).

use super::*;

/// #3368: a flat or ball taper tip rides the project file, and only such a
/// file stepped to `TIP_FORM_PROJECT_VERSION` while the tip-form rung led
/// the ladder, so an older build refused it instead of reading the tip as
/// sharp (a smaller tool). A file with only sharp tapers keeps
/// `PROJECT_VERSION` and writes no tip key, so an older build still opens
/// it. Since #3153 stepped `PROJECT_VERSION` past the tip-form step (v80),
/// every file says `PROJECT_VERSION` and the tip keys ride the
/// unconditional ladder; a v79 file - written while the rung led - still
/// opens and reads its tips whole.
#[test]
fn a_tip_form_round_trips_and_steps_the_project_version() {
    const { assert!(project::PROJECT_VERSION > project::TIP_FORM_PROJECT_VERSION) };
    let Some((_, sharp)) = catalog().into_iter().find(|(n, _)| *n == "CM-0600-90") else {
        panic!("the catalog has CM-0600-90");
    };
    let saved_with = |tools: &[(&str, Tool)]| {
        let world = new_world();
        let mut h = History::default();
        for (name, t) in tools {
            h.execute(&world, AddTool::new(&world, name, t.clone()).expect("a sane tool"));
        }
        project::save_text(&world).expect("saved")
    };
    let only_sharp = saved_with(&[("CM", sharp.clone())]);
    let doc: serde_json::Value = serde_json::from_str(&only_sharp).expect("json");
    assert_eq!(doc["version"], serde_json::json!(project::PROJECT_VERSION), "no tip form, no step");
    assert!(!only_sharp.contains("tip_form") && !only_sharp.contains("tip_diameter"), "{only_sharp}");
    let flat = Tool { tip_form: camcraft_app::tools::TaperTip::Flat, tip_diameter: 1.0, ..sharp.clone() };
    let ball = Tool { tip_form: camcraft_app::tools::TaperTip::Ball, corner_r: 0.5, ..sharp.clone() };
    let text = saved_with(&[("CM", sharp.clone()), ("FLAT", flat.clone()), ("BALL", ball.clone())]);
    let doc: serde_json::Value = serde_json::from_str(&text).expect("json");
    assert_eq!(doc["version"], serde_json::json!(project::written_project_version(true)), "a tip form steps the version");
    assert!(project::written_project_version(true) >= project::TIP_FORM_PROJECT_VERSION, "an older build refuses a tip-form file");
    assert_eq!(doc["version"], serde_json::json!(project::PROJECT_VERSION), "the tip form rides the unconditional version");
    let world = new_world();
    project::open(&world, &text).expect("this build reads its own tip-form file");
    for (name, want) in [("CM", &sharp), ("FLAT", &flat), ("BALL", &ball)] {
        let got = model::find_by_name(&world, name).and_then(|e| model::tool_of(&world, &e)).expect("tool");
        let shape = |t: &Tool| (t.kind, t.diameter, t.corner_r, t.tip_angle, t.tip_form, t.tip_diameter);
        assert_eq!(shape(&got), shape(want), "{name} round-trips");
    }
    assert_eq!(project::save_text(&world).expect("saved again"), text, "byte for byte");
    // A v79 file - written while the tip-form rung led the ladder -
    // still opens and reads its tips whole: it is the v78 file it
    // says, plus the keys this build reads natively.
    let mut v79: serde_json::Value = serde_json::from_str(&text).expect("json");
    v79["version"] = serde_json::json!(project::TIP_FORM_PROJECT_VERSION);
    let raw79 = serde_json::to_string(&v79).expect("json");
    let world = new_world();
    project::open(&world, &raw79).expect("a v79 tip-form file reads natively");
    let got = model::find_by_name(&world, "FLAT").and_then(|e| model::tool_of(&world, &e)).expect("tool");
    assert_eq!((got.tip_form, got.tip_diameter), (flat.tip_form, flat.tip_diameter), "the v79 tip reads whole");
}
