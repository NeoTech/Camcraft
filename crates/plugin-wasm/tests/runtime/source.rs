//! The `source` interface: "" is the imported file; another path needs the `input_folder` grant and a plain
//! relative path. `FileSource` reads files on disk and refuses a symbolic link.

use camcraft_plugin::{Grant, Package, PluginError};
use camcraft_plugin_wasm::{FileSource, ImportOutput, MemorySource, RunControl, Source, run_importer};
use serde_json::json;

use crate::{WRITE_MODEL, component, data, good_data, manifest_with};

/// Calls `call` (read or resolve) on the path at 5000. On an error the plugin returns that error as its
/// own; on success it logs the bytes (read) or the spelled path (resolve), writes the model and returns ok.
fn body(call: &str, len: usize) -> String {
    let args = match call {
        "read" => format!("(i32.const 5000) (i32.const {len}) (i64.const 0) (i32.const 64) (i32.const 512)"),
        _ => format!("(i32.const 5000) (i32.const {len}) (i32.const 512)"),
    };
    let (ptr, n) = if call == "read" { (516, 520) } else { (520, 524) };
    format!(
        r#"
      (call ${call} {args})
      (if (i32.load8_u (i32.const 512))
        (then
          (i32.store (i32.const 1024) (i32.const 1))
          (i32.store (i32.const 1028) (i32.load8_u (i32.const 516)))
          (i32.store (i32.const 1032) (i32.load (i32.const 520)))
          (i32.store (i32.const 1036) (i32.load (i32.const 524)))
          (i32.store (i32.const 1040) (i32.load (i32.const 528)))
          (i32.store (i32.const 1044) (i32.load (i32.const 532)))
          (return (i32.const 1024))))
      (call $log (i32.const 1) (i32.load (i32.const {ptr})) (i32.load (i32.const {n})))
      {WRITE_MODEL}
      (i32.const 1024)"#
    )
}

/// Runs `call` on `path` with a package that asks for the input folder, under a grant that gives it or not.
fn run_on(call: &str, path: &str, granted: bool) -> Result<ImportOutput, PluginError> {
    let module = format!("{}{}", good_data(), data(5000, path.as_bytes()));
    let bytes = component("", &module, &body(call, path.len()));
    let package = Package::new(manifest_with(json!({}), json!({ "input_folder": true })), bytes).expect("package");
    let mut grant = Grant::approve(&package);
    grant.input_folder = granted;
    let source = MemorySource::new("asm.tmesh", b"MAIN".to_vec()).with_file("side.bin", b"SIDE".to_vec());
    run_importer(&package, &grant, Box::new(source), "mesh", "{}", &RunControl::default())
}

fn logged(result: Result<ImportOutput, PluginError>) -> String {
    match result {
        Ok(out) => out.log.first().map(|l| l.text.clone()).unwrap_or_default(),
        Err(e) => panic!("{e:?}"),
    }
}

#[test]
fn the_imported_file_is_path_empty() {
    assert_eq!(logged(run_on("read", "", false)), "MAIN");
}

#[test]
fn a_file_next_to_it_needs_the_input_folder_grant() {
    match run_on("read", "side.bin", false) {
        Err(PluginError::PermissionDenied(why)) => assert!(why.contains("input_folder"), "{why}"),
        other => panic!("{other:?}"),
    }
    assert_eq!(logged(run_on("read", "side.bin", true)), "SIDE");
}

#[test]
fn a_path_that_is_not_plain_and_relative_is_refused() {
    for path in ["../side.bin", ".hidden", "/side.bin", "a\\b", "a//b", "./side.bin", "c:side.bin"] {
        match run_on("read", path, true) {
            Err(PluginError::PermissionDenied(_)) => {}
            other => panic!("{path}: {other:?}"),
        }
    }
}

#[test]
fn a_missing_file_is_invalid_input_with_its_field() {
    match run_on("read", "none.bin", true) {
        Err(PluginError::InvalidInput(why)) => assert!(why.starts_with("path: there is no file"), "{why}"),
        other => panic!("{other:?}"),
    }
}

#[test]
fn resolve_gives_the_spelling_of_the_folder() {
    assert_eq!(logged(run_on("resolve", "SIDE.BIN", true)), "side.bin");
    assert!(matches!(run_on("resolve", "SIDE.BIN", false), Err(PluginError::PermissionDenied(_))));
}

#[test]
fn a_file_source_reads_the_disk_and_refuses_links() {
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("plugin-wasm-file-source");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("Parts")).expect("dir");
    std::fs::write(dir.join("main.tmesh"), b"MAIN-FILE").expect("main");
    std::fs::write(dir.join("Parts/Side.bin"), b"SIDE").expect("side");
    let mut source = FileSource::new(&dir.join("main.tmesh")).expect("source");
    assert_eq!(source.name(), "main.tmesh");
    assert_eq!(source.size("").expect("size"), Some(9));
    let mut buf = [0u8; 4];
    assert_eq!(source.read_at("", 5, &mut buf).expect("read"), 4);
    assert_eq!(&buf, b"FILE");
    assert_eq!(source.size("Parts/Side.bin").expect("size"), Some(4));
    assert_eq!(source.size("none.bin").expect("size"), None);
    assert_eq!(source.resolve("parts/side.BIN").expect("resolve"), Some("Parts/Side.bin".into()));
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(dir.join("Parts/Side.bin"), dir.join("link.bin")).expect("link");
        assert!(source.size("link.bin").is_err(), "a link is not read");
        std::os::unix::fs::symlink(dir.join("Parts"), dir.join("linked")).expect("link");
        assert!(source.read_at("linked/Side.bin", 0, &mut buf).is_err(), "a linked folder is not read");
        assert!(FileSource::new(&dir.join("link.bin")).is_err());
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// A folder link whose case differs from the asked path is refused before it is followed: the plugin learns
/// nothing about what lies behind it (a file there and a missing one are refused alike).
#[cfg(unix)]
#[test]
fn resolve_refuses_a_linked_folder_before_it_looks_inside() {
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("plugin-wasm-resolve-link");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("in")).expect("dir");
    std::fs::create_dir_all(dir.join("outside")).expect("outside");
    std::fs::write(dir.join("in/main.tmesh"), b"MAIN").expect("main");
    std::fs::write(dir.join("outside/secret.bin"), b"SECRET").expect("secret");
    std::os::unix::fs::symlink(dir.join("outside"), dir.join("in/Linked")).expect("link");
    let mut source = FileSource::new(&dir.join("in/main.tmesh")).expect("source");
    for path in ["linked/secret.bin", "linked/missing.bin", "LINKED/secret.bin"] {
        match source.resolve(path) {
            Err(e) => assert!(e.to_string().contains("symbolic link"), "{path}: {e}"),
            Ok(found) => panic!("{path}: a linked folder was followed: {found:?}"),
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// A file used as a folder part is not there: no error from the disk.
#[test]
fn resolve_through_a_file_finds_nothing() {
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("plugin-wasm-resolve-file");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("dir");
    std::fs::write(dir.join("main.tmesh"), b"MAIN").expect("main");
    std::fs::write(dir.join("Side.bin"), b"SIDE").expect("side");
    let mut source = FileSource::new(&dir.join("main.tmesh")).expect("source");
    assert_eq!(source.resolve("side.BIN/part.bin").expect("resolve"), None);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A file named without a folder is in the current folder: its neighbours resolve there.
#[test]
fn a_file_named_without_a_folder_resolves_in_the_current_folder() {
    // The test runs in this crate's folder, which holds Cargo.toml.
    let mut source = FileSource::new(std::path::Path::new("Cargo.toml")).expect("source");
    assert_eq!(source.resolve("CARGO.toml").expect("resolve"), Some("Cargo.toml".into()));
}
