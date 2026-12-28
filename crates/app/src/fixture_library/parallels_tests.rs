//! The list of the user's parallels in the library file.
//! Provenance: our own tests.

use super::{mesh, scratch, vise};
use crate::fixture_library::{
    ParallelSize, add_entries, add_item, backup_path, check_parallels, library_path, library_text, load_library, matching_parallel, parse_library,
    save, save_parallels, starter_parallels,
};

#[test]
fn own_parallels_require_a_version_four_reader() {
    let text = r#"{"format":"camcraft-fixtures","version":4,"units":"mm","fixtures":[],"parallels":[{"height":16.0,"thickness":8.0}]}"#;
    let library = parse_library(text).expect("valid own set");
    assert_eq!(library.version(), 4);
    let saved = library_text(&library).expect("save");
    assert!(saved.contains("16.0"), "{saved}");
}

#[test]
fn own_parallels_two_windows_keep_fixtures_and_the_last_seen_set() {
    let dir = scratch("windows");
    let path = library_path(&dir);
    let initial = load_library(&path).expect("empty");
    assert_eq!(initial.parallels, None, "the starter set is not the user's");
    let shown = starter_parallels();
    assert_eq!(shown.iter().map(|p| p.height).collect::<Vec<_>>(),
        [14., 16., 18., 20., 22., 24., 26., 28., 30., 32., 35., 40., 45., 50.]);
    assert!(shown.iter().all(|p| p.thickness == 8. && p.length.is_none()));
    let own = vec![ParallelSize { height: 17., thickness: 5., length: Some(84.) }];
    add_entries(&path, vec![mesh("Plate")], false).expect("v1");
    save_parallels(&path, None, own.clone()).expect("first window");
    assert!(backup_path(&path).exists());
    assert!(save_parallels(&path, None, shown.clone()).is_err(), "stale second window");
    let latest = load_library(&path).expect("v4");
    assert_eq!(latest.parallels.as_ref(), Some(&own));
    assert_eq!(latest.fixtures, [mesh("Plate")]);
    add_item(&path, vise("Second vise", 150.), false).expect("unrelated change");
    save_parallels(&path, Some(&own), shown.clone()).expect("seen set still current");
    assert!(save_parallels(&path, Some(&own), vec![]).is_err(), "stale second edit");
    let latest = load_library(&path).expect("v4");
    assert_eq!(latest.parallels, Some(shown));
    assert!(latest.has("Second vise"));
    save(&path, &[mesh("New plate")]).expect("legacy mesh-only writer");
    let after = load_library(&path).expect("reread");
    assert_eq!(after.parallels, latest.parallels);
    assert_eq!(after.items, latest.items);
    assert_eq!(after.fixtures, [mesh("New plate")]);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn own_parallels_bad_or_future_files_are_never_overwritten() {
    let dir = scratch("protected");
    std::fs::create_dir_all(&dir).expect("folder");
    let path = library_path(&dir);
    let size = ParallelSize { height: 16., thickness: 8., length: None };
    assert_eq!(matching_parallel(&[size], 16.0099), Some(size));
    assert_eq!(matching_parallel(&[size], 16.0101), None);
    for n in [0., -1., f64::INFINITY, f64::NAN] {
        assert!(check_parallels(&[ParallelSize { height: n, ..size }]).is_err());
        assert!(check_parallels(&[ParallelSize { thickness: n, ..size }]).is_err());
        assert!(check_parallels(&[ParallelSize { length: Some(n), ..size }]).is_err());
    }
    for text in [
        "{",
        r#"{"format":"camcraft-fixtures","version":5,"units":"mm","fixtures":[]}"#,
        r#"{"format":"camcraft-fixtures","version":4,"units":"mm","fixtures":[]}"#,
        r#"{"format":"camcraft-fixtures","version":4,"units":"mm","fixtures":[],"parallels":[{"height":-1,"thickness":8}]}"#,
    ] {
        std::fs::write(&path, text).expect("write");
        assert!(save_parallels(&path, None, vec![size]).is_err(), "{text}");
        assert_eq!(std::fs::read_to_string(&path).expect("unchanged"), text);
    }
    let _ = std::fs::remove_dir_all(dir);
}
