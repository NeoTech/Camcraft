//! `camcraft-cli plugin`: check, install (and its dry run), approve, list, import into a new project that
//! is saved, and remove, run as the real binary on a plugins folder given by `CAMCRAFT_PLUGINS`. A refusal
//! is exit 1 with its reason on stderr; a wrong command line is exit 2.
//! Provenance: CamCraft's plugin design (docs/decisions/4831-plugins-3-app.md); all fixtures are invented here.

use std::path::Path;
use std::process::{Command, Output};

use serde_json::{Value, json};

use super::Client;
use super::plugin_fixture::{ID, box_stl, manifest, mesh_file, package, writes};

fn cli(plugins: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_camcraft-cli"))
        .arg("plugin")
        .args(args)
        .env("CAMCRAFT_PLUGINS", plugins)
        .output()
        .expect("the CLI runs")
}

/// Exit code and the JSON answer on stdout (null when there is none).
fn answer(o: &Output) -> (i32, Value) {
    let out = String::from_utf8_lossy(&o.stdout);
    (o.status.code().unwrap_or(-1), serde_json::from_str(&out).unwrap_or(Value::Null))
}

fn stderr(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}

#[test]
fn the_cli_reviews_installs_approves_and_imports_into_a_saved_project() {
    let dir = tempfile::tempdir().expect("temp dir");
    let plugins = dir.path().join("plugins");
    let pkg = package(&dir.path().join("src"), &manifest(&["stl"]), &writes(&box_stl(dir.path())));
    let pkg = pkg.to_str().expect("utf-8 path");

    let (code, check) = answer(&cli(&plugins, &["check", pkg]));
    assert_eq!((code, check["ok"].clone()), (0, json!(true)), "{check}");
    let hash = check["hash"].as_str().expect("hash").to_owned();
    let (code, dry) = answer(&cli(&plugins, &["install", pkg, "--dry-run"]));
    assert_eq!((code, dry["hash"].as_str(), dry["installed"].clone()), (0, Some(hash.as_str()), json!(false)));
    assert!(!plugins.exists(), "a dry run writes nothing");
    let (code, _) = answer(&cli(&plugins, &["install", pkg]));
    assert_eq!(code, 0);
    let (_, list) = answer(&cli(&plugins, &["list"]));
    assert_eq!(list["plugins"][0]["approved"], json!(false), "{list}");

    let file = mesh_file(dir.path());
    let file = file.to_str().expect("utf-8 path");
    let o = cli(&plugins, &["import", &format!("{ID}.mesh"), file]);
    assert_eq!(answer(&o).0, 1, "an unapproved plugin is refused");
    assert!(stderr(&o).contains("is not approved"), "{}", stderr(&o));

    let (code, _) = answer(&cli(&plugins, &["approve", ID, "--hash", &hash]));
    assert_eq!(code, 0);
    let (_, list) = answer(&cli(&plugins, &["list"]));
    assert_eq!((list["plugins"][0]["approved"].clone(), list["plugins"][0]["hash"].clone()), (json!(true), json!("ok")));

    let project = dir.path().join("part.camproj");
    let project_arg = project.to_str().expect("utf-8 path");
    let o = cli(&plugins, &["import", &format!("{ID}.mesh"), file, "--options", "{\"scale\":1}", "--save", project_arg]);
    let (code, out) = answer(&o);
    assert_eq!(code, 0, "{}", stderr(&o));
    assert_eq!((out["model"].clone(), out["facets"].clone()), (json!("part"), json!(12)), "{out}");
    assert_eq!(out["loss_report"]["items"][0]["code"], json!("colour"), "{out}");
    let mut c = Client::new();
    c.ok("open_project", json!({ "path": project }));
    assert_eq!(c.ok("get_job", json!({}))["models"][0]["name"], json!("part"), "the saved project holds the model");

    let (code, removed) = answer(&cli(&plugins, &["remove", ID]));
    assert_eq!((code, removed["removed"].clone()), (0, json!(ID)));
}

#[test]
fn an_import_does_not_save_over_a_file_that_exists() {
    // `--save` names a new project: a file there already is refused by name, before the plugin runs,
    // and keeps its bytes.
    let dir = tempfile::tempdir().expect("temp dir");
    let plugins = dir.path().join("plugins");
    let pkg = package(&dir.path().join("src"), &manifest(&["stl"]), &writes(&box_stl(dir.path())));
    let pkg = pkg.to_str().expect("utf-8 path");
    let (_, check) = answer(&cli(&plugins, &["check", pkg]));
    let hash = check["hash"].as_str().expect("hash").to_owned();
    assert_eq!(answer(&cli(&plugins, &["install", pkg])).0, 0);
    assert_eq!(answer(&cli(&plugins, &["approve", ID, "--hash", &hash])).0, 0);

    let project = dir.path().join("part.camproj");
    std::fs::write(&project, "the user's own project\n").expect("write");
    let file = mesh_file(dir.path());
    let o = cli(
        &plugins,
        &["import", &format!("{ID}.mesh"), file.to_str().expect("utf-8 path"), "--save", project.to_str().expect("utf-8 path")],
    );
    assert_eq!(answer(&o).0, 1, "a refusal: {}", stderr(&o));
    assert!(stderr(&o).contains("exists already"), "{}", stderr(&o));
    assert_eq!(std::fs::read_to_string(&project).expect("read"), "the user's own project\n", "the file is kept");
}

#[test]
fn a_save_name_that_cannot_be_checked_says_why() {
    // A `--save` name whose folder is a file cannot be checked: the refusal names the disk's own
    // error, not "exists already".
    let dir = tempfile::tempdir().expect("temp dir");
    let plugins = dir.path().join("plugins");
    let not_a_folder = dir.path().join("notes.txt");
    std::fs::write(&not_a_folder, "a file\n").expect("write");
    let project = not_a_folder.join("part.camproj");
    let file = mesh_file(dir.path());
    let o = cli(
        &plugins,
        &["import", &format!("{ID}.mesh"), file.to_str().expect("utf-8 path"), "--save", project.to_str().expect("utf-8 path")],
    );
    assert_eq!(answer(&o).0, 1, "a refusal: {}", stderr(&o));
    assert!(!stderr(&o).contains("exists already"), "{}", stderr(&o));
    assert!(stderr(&o).contains("cannot check"), "{}", stderr(&o));
}

#[test]
fn a_wrong_command_line_is_exit_2() {
    let dir = tempfile::tempdir().expect("temp dir");
    let plugins = dir.path().join("plugins");
    for args in [
        &[][..],
        &["frobnicate"],
        &["check"],
        &["list", "--dry-run"],
        &["approve", ID],
        &["approve", ID, "--hash"],
        &["import", "no-entry", "a.tmesh"],
        &["import", "a.b", "a.tmesh", "--save", "out.txt"],
        &["install", "x", "--dry-run", "--dry-run"],
        &["remove", ID, "--bogus"],
    ] {
        let o = cli(&plugins, args);
        assert_eq!(o.status.code(), Some(2), "{args:?}: {}", stderr(&o));
        assert!(o.stdout.is_empty(), "{args:?}");
    }
    let o = cli(&plugins, &["remove", ID]);
    assert_eq!(o.status.code(), Some(1), "a refusal is exit 1");
    assert!(stderr(&o).contains("no plugin"), "{}", stderr(&o));
}
