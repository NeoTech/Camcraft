//! #9624: selected user posts in the Library, including removal and restore.
//! Provenance: our own fixture and the real shell; no vendor material.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use camcraft_app::post_library::PostSource;
use camcraft_app::schema::PostRef;

use super::*;

const SCRIPT: &str = r#"
description = "Local test post";
programUnits = "mm";
extension = "tap";
serves = ["mill-turn"];
declaredOptions = {
  first: { type: "boolean", title: "Option 1", description: "First option", default: false },
  second: { type: "boolean", title: "Option 2", description: "Second option", default: false },
  third: { type: "boolean", title: "Option 3", description: "Third option", default: false },
  fourth: { type: "boolean", title: "Option 4", description: "Fourth option", default: false },
  fifth: { type: "boolean", title: "Option 5", description: "Fifth option", default: false },
  sixth: { type: "boolean", title: "Option 6", description: "Sixth option", default: false },
  seventh: { type: "boolean", title: "Option 7", description: "Seventh option", default: false }
};
function onOpen() { writeln("(LOCAL)"); }
function onLinear(x, y, z) { writeln("G1"); }
"#;

struct Fixture {
    root: PathBuf,
    user: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let root = std::env::temp_dir().join(format!(
            "camcraft-post-9624-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let user = root.join("user");
        std::fs::create_dir_all(&user).expect("user folder");
        let mut scan = posting::post_scan();
        scan.extra.clear();
        crate::egui_app::post_pick::SCAN_FOR_TEST.with(|s| *s.borrow_mut() = Some(scan));
        crate::egui_app::post_pick::USER_DIR_FOR_TEST
            .with(|s| *s.borrow_mut() = Some(user.clone()));
        Self { root, user }
    }

    fn file(&self, name: &str) -> PathBuf {
        self.user.join(name)
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        crate::egui_app::post_pick::SCAN_FOR_TEST.with(|s| *s.borrow_mut() = None);
        crate::egui_app::post_pick::USER_DIR_FOR_TEST.with(|s| *s.borrow_mut() = None);
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn id(path: &Path) -> String {
    path.display().to_string()
}

fn write(path: &Path) {
    std::fs::write(path, SCRIPT).expect("write a user post");
}

fn select(h: &mut H, path: &Path) {
    h.state_mut()
        .state
        .pending
        .push_back(CommandKind::SelectPostFile(path.to_path_buf()));
    h.state_mut().state.drain_actions();
    assert_eq!(
        posting::post_of(&h.state().state.world),
        PostRef::File(id(path))
    );
    h.state_mut().state.post_pane.selected = None;
    lib::show(&mut h.state_mut().state);
    h.run_steps(3);
}

fn details(h: &H, path: &Path) {
    let id = id(path);
    let v = view(h);
    let (slot, row) = v.row(&id).expect("the selected user post is listed");
    assert_eq!(slot, 1);
    assert!(
        !row.missing,
        "a readable selected user post is not file missing; got {:?}",
        row.cells
    );
    assert!(!row.refused);
    assert_eq!(row.cells[5], USER_SCRIPT);
    assert_eq!(row.cells[4], "1");
    assert_eq!(row.used_by, ["Setup1"]);
    assert_eq!(row.cells[2], "tap");
    assert_eq!(row.cells[3], "mm");
    assert_eq!(row.cells[SERVES], "mill-turning");
    assert!(
        v.groups
            .iter()
            .flat_map(|g| &g.rows)
            .filter(|r| r.id == id)
            .count()
            == 1
    );
    assert!(!v.count.contains("refused"), "{}", v.count);
    let e = h
        .state()
        .state
        .post_pane
        .selected_entry()
        .expect("the selected user post has its detail entry");
    assert_eq!(e.source, PostSource::File(path.to_path_buf()));
    assert_eq!(e.description, "Local test post");
    assert_eq!(e.serves, Some(vec!["mill-turn".to_owned()]));
    assert_eq!(e.options.len(), 7);
    assert_eq!(e.options[0].title, "Option 1");
    assert_eq!(e.options[6].title, "Option 7");
}

fn refresh(h: &mut H) {
    h.get_by_role_and_label(Role::Button, "Refresh").click();
    h.run_steps(4);
}

fn mount(h: &mut H) {
    let mut machine = camcraft_app::machine::parse_mch(
        posting::builtin_machine_text("Mill-turn").expect("mill-turn fixture"),
    )
    .expect("machine");
    for name in ["A", "B"] {
        machine.axes.push(camcraft_app::machine::AxisLimits {
            name: name.to_owned(),
            rotary: true,
            ..Default::default()
        });
    }
    assert_eq!(machine.axes.len(), 6);
    camcraft_app::testkit::machine(&h.state().state.world, "six-axis.mch", Some(&machine));
    h.run_steps(3);
}

#[test]
fn a_readable_selected_user_post_is_not_missing_and_has_detail() {
    let f = Fixture::new();
    let path = f.file("local-user-post.cps");
    write(&path);
    assert_eq!(
        camcraft_app::post_store::user_files(&f.user).expect("user post list"),
        vec![path.clone()]
    );
    assert!(
        camcraft_app::post_store::user_row(&path)
            .get("problem")
            .is_none()
    );
    let mut h = page_at(Vec2::new(1280.0, 720.0), true);
    mount(&mut h);
    select(&mut h, &path);
    details(&h, &path);
    assert!(
        h.query_by_label("Option 1").is_some(),
        "the Options tab shows the manifest"
    );
    let capability_labels = |h: &H| h.query_all_by_label("mill-turning").count();
    let in_table = capability_labels(&h);
    assert!(
        in_table > 0,
        "the table shows the selected post's capability"
    );
    h.get_by_role_and_label(Role::Button, "Capabilities")
        .click();
    h.run_steps(3);
    assert!(
        capability_labels(&h) > in_table,
        "the detail also shows the selected post's capability"
    );
    h.get_by_role_and_label(Role::Button, "Used by").click();
    h.run_steps(3);
    assert!(
        h.query_by_label("Setup1").is_some(),
        "the Used by tab names the setup"
    );
    assert!(
        off(&h, "Use for Setup1"),
        "the selected file is already the setup's post"
    );
}

#[test]
fn refresh_tracks_remove_restore_and_invalid_without_changing_the_selected_post() {
    let f = Fixture::new();
    let path = f.file("refresh-user.cps");
    write(&path);
    let mut h = page_at(Vec2::new(1280.0, 720.0), true);
    select(&mut h, &path);
    details(&h, &path);
    let reads = camcraft_app::post_store::library_reads();
    h.run_steps(8);
    assert_eq!(
        camcraft_app::post_store::library_reads(),
        reads,
        "a still frame rereads no script"
    );
    std::fs::remove_file(&path).expect("remove selected post");
    h.run_steps(3);
    details(&h, &path);
    refresh(&mut h);
    assert!(
        camcraft_app::post_store::library_reads() > reads,
        "Refresh reads again"
    );
    let v = view(&h);
    let (_, row) = v
        .row(&id(&path))
        .expect("missing selected path stays in the list");
    assert!(row.missing && row.refused);
    assert_eq!(row.cells[5], MISSING);
    assert_eq!(row.used_by, ["Setup1"]);
    assert_eq!(
        posting::post_of(&h.state().state.world),
        PostRef::File(id(&path))
    );
    assert_eq!(
        h.state().state.post_pane.selected.as_deref(),
        Some(id(&path).as_str())
    );
    assert!(v.count.contains("1 refused"));
    assert!(h.state().state.post_pane.selected_entry().is_none());
    write(&path);
    refresh(&mut h);
    details(&h, &path);
    assert_eq!(
        posting::post_of(&h.state().state.world),
        PostRef::File(id(&path))
    );
    assert_eq!(
        h.state().state.post_pane.selected.as_deref(),
        Some(id(&path).as_str())
    );
    std::fs::write(&path, [0xff, 0xfe]).expect("invalid UTF-8");
    refresh(&mut h);
    let v = view(&h);
    let (_, row) = v.row(&id(&path)).expect("a present invalid file is a row");
    assert!(!row.missing && row.refused);
    assert_eq!(row.cells[5], REFUSED);
    let e = h
        .state()
        .state
        .post_pane
        .selected_entry()
        .expect("the invalid entry retains its reason");
    assert!(
        e.problem
            .as_deref()
            .is_some_and(|s| s.contains("utf-8") || s.contains("UTF-8"))
    );
    assert_eq!(
        posting::post_of(&h.state().state.world),
        PostRef::File(id(&path))
    );
    assert!(v.count.contains("1 refused"));
}

#[test]
fn selected_outside_user_folder_is_retained_and_same_basename_is_not_deduplicated() {
    let f = Fixture::new();
    let outside = f.root.join("outside");
    std::fs::create_dir(&outside).expect("outside folder");
    let selected = outside.join("same.cps");
    let other = f.file("same.cps");
    write(&selected);
    write(&other);
    let mut h = page_at(Vec2::new(1280.0, 720.0), true);
    select(&mut h, &selected);
    details(&h, &selected);
    assert!(
        view(&h).row(&id(&other)).is_some(),
        "a different full path is another post"
    );
    camcraft_app::session_files::add_post(&id(&selected), SCRIPT)
        .expect("retain overlapping session post");
    h.run_steps(3);
    assert_eq!(
        view(&h)
            .groups
            .iter()
            .flat_map(|g| &g.rows)
            .filter(|r| r.id == id(&selected))
            .count(),
        1
    );
    assert_eq!(
        h.state()
            .state
            .post_pane
            .selected_entry()
            .map(|e| &e.source),
        Some(&PostSource::File(selected.clone()))
    );
    let session = "9624-session-only.cps";
    camcraft_app::session_files::add_post(session, SCRIPT).expect("retain a session-only post");
    h.run_steps(3);
    assert_eq!(
        view(&h)
            .groups
            .iter()
            .flat_map(|g| &g.rows)
            .filter(|r| r.id == session)
            .count(),
        1
    );
    assert_eq!(
        h.state()
            .state
            .post_pane
            .entries
            .as_ref()
            .and_then(|e| e.iter().find(|e| e.id == session))
            .map(|e| &e.source),
        Some(&PostSource::Session)
    );
}

#[test]
fn selected_nonmatching_user_file_stays_visible_while_another_is_hidden_until_show_all() {
    let f = Fixture::new();
    let selected = f.file("selected-jet.cps");
    let other = f.file("other-jet.cps");
    let script = SCRIPT.replace("mill-turn", "waterjet");
    std::fs::write(&selected, &script).expect("selected waterjet post");
    std::fs::write(&other, &script).expect("other waterjet post");
    let mut h = page_at(Vec2::new(1280.0, 720.0), true);
    mount(&mut h);
    select(&mut h, &selected);
    let v = view(&h);
    assert_eq!(
        v.row(&id(&selected)).map(|(slot, _)| slot),
        Some(crate::egui_app::post_process_window::rows::OTHERS)
    );
    assert!(v.row(&id(&other)).is_none());
    h.get_by_role_and_label(Role::CheckBox, SHOW_ALL_LABEL)
        .click();
    h.run_steps(3);
    assert!(view(&h).row(&id(&other)).is_some());
    assert_eq!(
        posting::post_of(&h.state().state.world),
        PostRef::File(id(&selected))
    );
}

#[test]
fn a_stale_scan_distinguishes_not_found_from_a_present_invalid_file() {
    let f = Fixture::new();
    let path = f.file("stale.cps");
    let scan = posting::FolderScan {
        extra: vec![("stale".into(), path.clone())],
        ..Default::default()
    };
    let entry = |scan: &posting::FolderScan| {
        camcraft_app::post_store::library(scan)
            .into_iter()
            .find(|e| e.id == id(&path))
            .expect("one file")
    };
    let missing = entry(&scan);
    assert!(missing.missing && missing.problem.is_some());
    std::fs::write(&path, [0xff]).expect("invalid file");
    let invalid = entry(&scan);
    assert!(!invalid.missing && invalid.problem.is_some());
    std::fs::remove_file(&path).expect("remove file");
    std::fs::create_dir(&path).expect("a present directory");
    let directory = entry(&scan);
    assert!(!directory.missing && directory.problem.is_some());
}
