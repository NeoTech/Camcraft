//! #9378: load the LNC post by path before confirming a synthetic installation.
//! Provenance: CamCraft's VMC and generated face fixture, no measured machine data.
//! Gate map: covers app::commands, app::posting, app::setup_post_options, assets/posts/lnc-m6800.cps.

use super::*;
use camcraft_app::commands::{SetPostScriptOptions, SetSetupPost, SetSetupPostScriptOptions};
use camcraft_app::post::options::OptionValue;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::Path;

fn face_job() -> (World, History, PostRef) {
    let world = new_world();
    let mut h = History::default();
    let mut file: Value =
        serde_json::from_str(include_str!("../../../../assets/machines/vmc.mch")).unwrap();
    file["general"]["model"] = json!("SYIL X7");
    file["controller"]["identity"] = json!({"model": "LNC M6800", "nc_software": "synthetic"});
    file["tooling"] = json!({"tool_change": "changer", "max_tool_number": 16});
    file["kinematics"]["default"]["parts"][0]["parts"][1]["safe_retract"] = json!(-2.5);
    let machine = camcraft_app::machine::parse_mch(&file.to_string()).expect("synthetic X7");
    let mount = LoadMachine::new(&world, "synthetic-x7.mch".into(), Some(machine)).expect("mount");
    h.execute(&world, mount);
    h.execute(
        &world,
        CreateSetup::new(&world, None, None).expect("Setup1"),
    );
    box_stock(&world, &mut h, 20.0, 12.0, 20.0);
    add_tool(&world, &mut h, "EM-0400-2FL");
    let face = CreateOperation::new(&world, "Face1", "EM-0400-2FL", SrcRef::Stock, face_params());
    h.execute(&world, face.expect("create face"));
    h.execute(
        &world,
        GenerateOperation::new(&world, "Face1").expect("generate face"),
    );

    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/posts/lnc-m6800.cps");
    (world, h, PostRef::File(path.display().to_string()))
}

fn confirmations(software: &str, units: &str) -> BTreeMap<String, OptionValue> {
    BTreeMap::from([
        (
            "verifiedM6800Software".into(),
            OptionValue::Str(software.into()),
        ),
        (
            "verifiedControlUnits".into(),
            OptionValue::Str(units.into()),
        ),
    ])
}

fn refused(world: &World, path: &Path, why: &str) {
    let err = posting::post_setup(world, path).expect_err("unverified installation");
    assert!(err.contains(why), "{err}");
    assert!(!path.exists(), "a refusal must write no program");
}

fn posts_face(world: &World, path: &Path) {
    posting::post_setup(world, path).expect("verified face posts");
    let nc = std::fs::read_to_string(path).expect("written program");
    std::fs::remove_file(path).unwrap();
    assert_eq!(nc.lines().next(), Some("G17 G40 G80 G90 G94"));
    assert!(
        nc.lines()
            .any(|line| line.starts_with("G01 X") && line.ends_with(" F1200.000")),
        "{nc}"
    );
    let mut end = nc.lines().rev();
    assert_eq!(end.next(), Some("M30"));
    assert_eq!(end.next(), Some("G90 G53 Z-2.500"));
}

#[test]
fn document_post() {
    let (world, mut h, post) = face_job();
    h.execute(
        &world,
        SelectPost::new(&world, post.clone()).expect("load the document post"),
    );
    let path = tmp_nc("lnc-document");
    refused(&world, &path, "verify this installation");
    for (software, units, why) in [
        ("different", "mm", "verify this installation"),
        ("synthetic", "unverified", "verify control units"),
        ("synthetic", "inch", "verify control units"),
    ] {
        let options = SetPostScriptOptions::for_post(&world, &post, confirmations(software, units));
        h.execute(&world, options.expect("document options"));
        refused(&world, &path, why);
    }
    let options = SetPostScriptOptions::for_post(&world, &post, confirmations("synthetic", "mm"));
    h.execute(&world, options.expect("document options"));
    posts_face(&world, &path);
}

#[test]
fn setup_post() {
    let (world, mut h, post) = face_job();
    let select = SetSetupPost::new(&world, "Setup1", Some(post.clone()));
    h.execute(&world, select.expect("load the setup's own post"));
    assert_eq!(posting::document_post_of(&world), PostRef::Builtin);
    let path = tmp_nc("lnc-setup");
    refused(&world, &path, "verify this installation");
    let options = SetSetupPostScriptOptions::for_setup_post(
        &world,
        "Setup1",
        &post,
        confirmations("synthetic", "mm"),
    );
    h.execute(&world, options.expect("setup options"));
    posts_face(&world, &path);
}
