//! Regression pins for the post verdict of the headless check.
//! Provenance: our own report fixture for review #4471.

use super::{inputs::PostManifest, post_checks, program::Program, report::Report};

#[test]
fn a_post_failure_never_prints_pass_after_an_earlier_failure() {
    let program = Program {
        sections: Vec::new(),
        inch: true,
        mm: false,
        first_sweep: None,
        turns: Vec::new(),
        smoothing: Vec::new(),
    };
    let post = PostManifest {
        name: "mill-mm.cps".to_owned(),
        extension: "nc".to_owned(),
        serves: None,
        units: Some(vec!["mm".to_owned()]),
        work_offset_max: 6,
        dialect: None,
    };
    let mut report = Report::default();
    report.fail("earlier check", "an earlier check failed");
    post_checks(&program, Some(&post), None, &mut report);
    let out = report.text();
    assert!(
        out.contains("FAIL        post: the program states G20 (inch)"),
        "{out}"
    );
    assert!(!out.contains("PASS        post:"), "{out}");
}

/// #9791: `camcraft-sim check` refuses a stated numeric limit that is not a number,
/// naming both the file and the field.
#[test]
fn read_machine_refuses_a_non_numeric_spindle_max_speed() {
    let dir = std::env::temp_dir().join(format!("simview-9791-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    let path = dir.join("bad_max_speed.mch");
    let text = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/machines/vmc.mch"),
    )
    .expect("read vmc");
    let bad = text.replace("\"max_speed\": 12000.0", "\"max_speed\": \"4500\"");
    assert_ne!(bad, text, "vmc.mch max_speed replaced");
    std::fs::write(&path, bad).expect("write machine");
    let err = super::inputs::read_machine(path.to_str().expect("utf8")).expect_err("must refuse");
    let _ = std::fs::remove_dir_all(&dir);
    assert!(
        err.contains("bad_max_speed.mch") && err.contains("max_speed"),
        "expected file and field in refusal: {err}"
    );
}
