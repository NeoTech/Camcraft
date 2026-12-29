//! Pins the quick tier's shipped-example rule (#3521): a post script, machine file, shipped example or
//! engine change runs the suites that post the shipped examples; a docs-only change does not.
//! Provenance: our own build law (AGENTS.md "Test the change, not everything").

use std::path::{Path, PathBuf};

use crate::example_suites::SUITES;
use crate::quick::{self, Diff, Quick};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).parent().map(Path::to_path_buf).unwrap_or_default()
}

/// The step names of the quick plan for a diff of `files` against the real tree.
fn step_names(files: &[&str]) -> Vec<String> {
    let changed: Vec<String> = files.iter().map(|s| s.to_string()).collect();
    let hunks = |_: &str| -> Vec<String> { Vec::new() };
    let diff = Diff { changed: &changed, untracked: &[], hunks: &hunks, before: &|_| None };
    match quick::plan(&root(), &diff, false) {
        Ok(Quick::Plan(p)) => p.steps.into_iter().map(|s| s.name).collect(),
        other => panic!("{files:?} did not plan: {other:?}"),
    }
}

const FOUR: [&str; 4] = [
    "app suites: example_catalog",
    "app suites: example_catalog_adaptive",
    "app suites: example_catalog_edge_work",
    "app suites: first_part_programs",
];

fn has_all(names: &[String], want: &[&str]) {
    for w in want {
        assert!(names.iter().any(|n| n == w), "{w} missing from {names:?}");
    }
}

#[test]
fn every_listed_example_suite_exists() {
    for bin in SUITES {
        assert!(root().join(format!("crates/app/tests/{bin}.rs")).is_file(), "{bin} is not an app test binary");
    }
}

#[test]
fn a_post_script_change_selects_the_shipped_example_suites() {
    has_all(&step_names(&["assets/posts/grblhal.cps"]), &FOUR);
}

#[test]
fn a_machine_file_change_selects_the_shipped_example_suites() {
    has_all(&step_names(&["assets/machines/3axis-vmc.mch"]), &FOUR);
}

#[test]
fn a_shipped_program_change_selects_first_part_programs() {
    let names = step_names(&["examples/first-router-part.nc"]);
    has_all(&names, &["app suites: first_part_programs", "app suites: first_router_part"]);
}

#[test]
fn a_catalog_case_change_selects_every_catalog_suite() {
    has_all(&step_names(&["examples/catalog/2d/first-part/case.toml"]), &FOUR);
}

#[test]
fn a_post_engine_change_selects_the_shipped_example_suites() {
    has_all(&step_names(&["crates/post/src/post/cnc.rs"]), &FOUR);
}

#[test]
fn a_docs_only_change_selects_no_shipped_example_suite() {
    let names = step_names(&["docs/decisions/README.md"]);
    for bin in SUITES {
        let step = format!("app suites: {bin}");
        assert!(!names.contains(&step), "{step} selected for a docs-only change: {names:?}");
    }
}

/// #9697 point 1: renaming a file out of `assets/posts/` keeps both old and new paths so post rules run.
#[test]
fn diff_paths_reports_both_old_and_new_paths_on_rename() {
    let dir = std::env::temp_dir().join(format!("xtask-9697-rename-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("assets/posts")).expect("posts dir");
    std::fs::create_dir_all(dir.join("archive")).expect("archive dir");
    let git = |args: &[&str]| {
        let out = std::process::Command::new("git").args(args).current_dir(&dir).output().expect("git");
        assert!(out.status.success(), "git {args:?} failed: {}", String::from_utf8_lossy(&out.stderr));
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    };
    git(&["init", "-b", "main"]);
    git(&["config", "user.name", "test"]);
    git(&["config", "user.email", "test@example.invalid"]);
    git(&["config", "diff.renames", "true"]);
    let content = (0..20).map(|i| format!("// line {i}\n")).collect::<String>();
    std::fs::write(dir.join("assets/posts/agie-native.cps"), &content).expect("seed");
    git(&["add", "."]);
    git(&["commit", "-m", "seed"]);
    let base = git(&["rev-parse", "HEAD"]);
    git(&["mv", "assets/posts/agie-native.cps", "archive/agie-native.cps"]);
    git(&["commit", "-m", "move"]);
    let got = crate::diff_paths(&dir, &base).expect("diff_paths");
    let _ = std::fs::remove_dir_all(&dir);
    assert!(got.contains(&"assets/posts/agie-native.cps".to_string()), "old path missing: {got:?}");
    assert!(got.contains(&"archive/agie-native.cps".to_string()), "new path missing: {got:?}");
    let names = step_names(&["assets/posts/agie-native.cps", "archive/agie-native.cps"]);
    has_all(&names, &FOUR);
}

/// #9697 point 2: `contour_whole_step` covers the motion contour modules it exercises (incl. PR #3487).
#[test]
fn contour_whole_step_is_selected_for_contour_motion_modules() {
    let maps = quick::gate_maps(&root()).expect("gate maps");
    for sub in ["contour_whole", "contour_whole_reach", "contour_depth", "contour_exterior", "contour_region", "contour_tab_at"] {
        let (picked, by_sub) = quick::suites_naming(&maps, "motion", "machining2d", sub).expect("suites_naming");
        assert!(by_sub, "motion::machining2d::{sub} should match by submodule");
        assert!(picked.iter().any(|k| k == "app:contour_whole_step"), "{sub}: contour_whole_step missing from {picked:?}");
    }
}

/// #9697 point 3: a change in `examples/agie/` selects `agie_native` and the UI `agie_post` tests,
/// plus the specific extra readers for `punch.*` and `reentrant-die.dxf`, without running the 9 suites.
#[test]
fn an_agie_example_change_selects_its_readers_not_the_nine_suites() {
    let names = step_names(&["examples/agie/punch.camscript"]);
    has_all(&names, &["app suites: agie_native", "app suites: stock_one_piece"]);
    assert!(!names.iter().any(|n| n == "app suites: wire_dxf_selection"), "{names:?}");
    for bin in SUITES {
        let step = format!("app suites: {bin}");
        assert!(!names.contains(&step), "{step} should not run for examples/agie/: {names:?}");
    }
    let ui_step = names.iter().find(|n| n == &crate::ui_readers::UI);
    assert!(ui_step.is_some(), "UI agie_post reader missing from {names:?}");

    let dxf = step_names(&["examples/agie/reentrant-die.dxf"]);
    has_all(&dxf, &["app suites: agie_native", "app suites: wire_dxf_selection"]);
}

/// #9697 point 4: an unreferenced file under `examples/` does not select the nine example suites.
#[test]
fn an_unreferenced_example_file_selects_no_shipped_example_suite() {
    for f in ["examples/models/gen_first_4axis_part_obj.py", "examples/README.md"] {
        let names = step_names(&[f]);
        for bin in SUITES {
            let step = format!("app suites: {bin}");
            assert!(!names.contains(&step), "{step} should not run for {f}: {names:?}");
        }
    }
    // Shipped models read by tests stay selected.
    has_all(&step_names(&["examples/models/first-4axis-part.obj"]), &FOUR);
}

/// #9697 point 5: path matching in example/catalog/UI-reader rules is ASCII case-insensitive like `quick.rs`.
#[test]
fn example_and_reader_path_matching_is_case_insensitive() {
    has_all(&step_names(&["ASSETS/POSTS/GRBLHAL.CPS"]), &FOUR);
    has_all(&step_names(&["EXAMPLES/First-Router-Part.NC"]), &FOUR);
    has_all(&step_names(&["EXAMPLES/CATALOG/2D/first-part/case.toml"]), &FOUR);
    has_all(&step_names(&["EXAMPLES/AGIE/PUNCH.CAMSCRIPT"]), &["app suites: agie_native", "app suites: stock_one_piece"]);
    assert!(step_names(&["EXAMPLES/MODELS/GEN_FIRST_4AXIS_PART_OBJ.PY"]).iter().all(|n| !n.starts_with("app suites: ")));
}
