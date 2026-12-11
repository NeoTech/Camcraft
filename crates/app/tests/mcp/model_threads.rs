//! #6374 (S3): `list_threads`, the read-only list of the modeled internal
//! threads that a STEP import found. The public interface plate holds two
//! M8x1.25 threads, each cut by a counterbore (class B2, "cut by another
//! feature"); the import answers with their count and replaces nothing. A
//! model that has no STEP text, or a scan that did not run to its end, or a
//! STEP model with no record, is never read as "no threads". The record
//! rides the project file, and a record that is not valid is dropped at load.
//! Provenance: our own pins; `plate/interface_plate_y.step`, `box.step`,
//! `cube.stl` and `sheet_gap/sheet_inner_gap.step` are the repo's own fixtures.
//!
//! Part of the `mcp` suite; its Gate map is in `tests/mcp.rs`.

use std::path::{Path, PathBuf};

use super::{Client, tmp_dir};
use serde_json::{Value, json};

fn fixture(rel: &str) -> String {
    let p: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/models").join(rel);
    p.display().to_string()
}

fn threads_of(file: &str) -> (Client, Value, Value) {
    let mut c = Client::new();
    let imported = c.ok("import_model", json!({ "path": fixture(file), "name": "part" }));
    let listed = c.ok("list_threads", json!({ "model": "part" }));
    (c, imported, listed)
}

#[test]
fn the_plate_import_counts_two_threads_and_list_threads_names_them() {
    let (_c, imported, l) = threads_of("plate/interface_plate_y.step");
    assert_eq!(imported["modeled_threads"], json!(2), "{imported}");
    assert!(imported.get("threads_not_checked").is_none(), "{imported}");
    assert_eq!(l["checked"], json!("complete"), "{l}");
    assert_eq!(l["ranges_valid"], json!(true), "{l}");
    let rows = l["threads"].as_array().expect("threads");
    assert_eq!(rows.len(), 2, "{l}");
    for (i, (row, x)) in rows.iter().zip([6.06, 38.06]).enumerate() {
        assert_eq!(row["id"], json!(i), "{row}");
        assert!((row["axis_origin"][0].as_f64().expect("x") - x).abs() < 0.01, "{row}");
        assert!((row["axis_origin"][1].as_f64().expect("y") - 131.0).abs() < 0.01, "{row}");
        assert_eq!(row["label"], json!("M8x1.25"), "{row}");
        assert_eq!(row["fit"]["kind"], json!("recognized"), "{row}");
        assert_eq!(row["fit"]["thread"]["name"], json!("M8x1.25"), "{row}");
        assert_eq!(row["hand"], json!("right"), "{row}");
        assert_eq!(row["ends"].as_array().map(|e| e.contains(&json!("general face"))), Some(true), "{row}");
        assert!((row["depth_mm"].as_f64().expect("depth") - 15.0).abs() < 0.05, "{row}");
        // The counterbore cuts the thread root: class B2.
        assert_eq!(row["state"], json!("not_replaceable"), "{row}");
        assert_eq!(row["cause"], json!("cut by another feature"), "{row}");
        assert_eq!(row["replaceable"], json!(false), "{row}");
        // A class B2 reason beats the class B1 list ("partial thread": under two turns are whole).
        assert!(row["unverified"].is_array(), "{row}");
        assert!(row["thread_facets"].as_u64().is_some_and(|n| n > 100), "{row}");
        assert!(row["end_facets"].as_u64().is_some_and(|n| n > 0), "{row}");
    }
}

#[test]
fn the_record_rides_the_project_file_and_a_record_that_is_not_valid_is_dropped() {
    let (mut c, _imported, before) = threads_of("plate/interface_plate_y.step");
    let dir = tmp_dir("threads-save");
    let file = dir.join("plate.camproj");
    c.ok("save_project", json!({ "path": file.display().to_string() }));
    let text = std::fs::read_to_string(&file).expect("the saved project");
    let doc: Value = serde_json::from_str(&text).expect("json");
    let row = |d: &Value| d["entities"].as_array().and_then(|r| r.iter().find(|e| e["name"] == "part")).expect("the part's row").clone();
    assert_eq!(row(&doc)["modeled_threads"]["threads"].as_array().map(Vec::len), Some(2), "the record is saved");

    let reopened = |doc: &Value, tag: &str| {
        let path = dir.join(format!("{tag}.camproj"));
        std::fs::write(&path, serde_json::to_string(doc).expect("json")).expect("write");
        let mut c2 = Client::new();
        c2.ok("open_project", json!({ "path": path.display().to_string() }));
        c2.ok("list_threads", json!({ "model": "part" }))
    };
    // As saved, the record comes back as it was.
    assert_eq!(reopened(&doc, "as-saved"), before);

    // A record that is not valid is dropped with the file kept: the model
    // reads as "threads not checked", never as "no threads".
    let tamper = |edit: &dyn Fn(&mut Value)| {
        let mut d = doc.clone();
        let rows = d["entities"].as_array_mut().expect("entities");
        let r = rows.iter_mut().find(|e| e["name"] == "part").expect("the part");
        edit(&mut r["modeled_threads"]);
        d
    };
    type Edit = Box<dyn Fn(&mut Value)>;
    let cases: [(&str, Edit); 6] = [
        ("number", Box::new(|m: &mut Value| m["threads"][0]["major_mm"] = json!("wide"))),
        ("axis", Box::new(|m: &mut Value| m["threads"][0]["axis_dir"] = json!([0.0, 0.0, 0.0]))),
        ("range", Box::new(|m: &mut Value| m["threads"][1]["thread_facets"] = json!([[0, 4_000_000_000_u64]]))),
        ("hand", Box::new(|m: &mut Value| m["threads"][0]["hand"] = json!("sideways"))),
        ("extra", Box::new(|m: &mut Value| m["future_key"] = json!(1))),
        ("unit", Box::new(|m: &mut Value| m["assumed_mm"] = json!(-1.0))),
    ];
    // The unit that was assumed for a file with no unit is kept with the record.
    let unit = reopened(&tamper(&|m: &mut Value| m["assumed_mm"] = json!(25.4)), "unit-kept");
    assert_eq!(unit["assumed_mm"], json!(25.4), "{unit}");
    assert_eq!(unit["threads"].as_array().map(Vec::len), Some(2), "{unit}");
    for (tag, edit) in &cases {
        let l = reopened(&tamper(edit.as_ref()), tag);
        assert_eq!(l["checked"], json!("not_checked"), "{tag}: {l}");
        assert!(l["reason"].as_str().is_some_and(|r| r.starts_with("threads not checked")), "{tag}: {l}");
        assert_eq!(l["threads"], json!([]), "{tag}: {l}");
    }
}

#[test]
fn a_model_with_no_step_text_is_not_applicable_and_a_missing_record_is_not_checked() {
    let (_c, imported, l) = threads_of("cube.stl");
    assert!(imported.get("modeled_threads").is_none(), "{imported}");
    assert_eq!(l["checked"], json!("not_applicable"), "{l}");
    assert!(l["reason"].as_str().is_some_and(|r| r.contains("no STEP text")), "{l}");

    // A STEP box has a record: complete, with no finds.
    let (_c, imported, l) = threads_of("box.step");
    assert_eq!(imported["modeled_threads"], json!(0), "{imported}");
    assert_eq!(l["checked"], json!("complete"), "{l}");
    assert_eq!(l["threads"], json!([]), "{l}");
}

#[test]
fn a_sheet_is_not_checked_and_the_answer_says_so() {
    let (_c, imported, l) = threads_of("sheet_gap/sheet_inner_gap.step");
    assert_eq!(imported["modeled_threads"], json!(0), "{imported}");
    assert!(imported["threads_not_checked"].as_str().is_some_and(|r| r.contains("sheet")), "{imported}");
    assert_eq!(l["checked"], json!("not_checked"), "{l}");
    assert!(l["reason"].as_str().is_some_and(|r| r.starts_with("threads not checked") && r.contains("sheet")), "{l}");
}

#[test]
fn list_threads_is_read_only_and_an_unknown_model_is_refused_by_name() {
    assert!(camcraft_app::mcp::provider::is_read_only_tool("list_threads"));
    let mut c = Client::new();
    let why = c.refused("list_threads", json!({ "model": "nothing" }));
    assert!(why.contains("no model named"), "{why}");
}
