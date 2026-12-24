//! #8278: the shared library folder, through the State. For each library
//! that follows it (machines, posts, fixtures, cut recipes): the changed
//! folder is the one that is read and written, and it is still in force
//! after a restart (a new State over the same preferences file). A folder
//! that is gone gives a diagnostic that names it, and nothing is written.
//! The Settings window takes the change back on Cancel.
//!
//! This file is a test binary of its own: the folder is a setting of the
//! process, so in a shared binary it would move the libraries of the tests
//! that run beside it. The tests here take one lock for the same reason.
//!
//! Gate map: covers ui::state (state_shared_library, state_prefs,
//! state_settings), app::shared_folder.
//! Provenance: our own tests over our own stores and preferences.

use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

use camcraft_app::geometry::{IDENTITY_Q, Point3, Triangle};
use camcraft_app::machine::library::{self as machines, MachineSource};
use camcraft_app::operation::{OpType, seed_params};
use camcraft_app::schema::Location;
use camcraft_app::{cut_recipe, fixture_library, machine, post_store, posting, prefs, shared_folder};
use camcraft_ui::state::State;
use solidcraft_ui_kit::prefs_window::Host;

static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

/// The places of one test: the shared folder and the preferences file.
struct Places {
    root: PathBuf,
    prefs: PathBuf,
    _lock: MutexGuard<'static, ()>,
}

impl Drop for Places {
    fn drop(&mut self) {
        shared_folder::set(None);
        let _ = std::fs::remove_dir_all(&self.root);
        if let Some(dir) = self.prefs.parent() {
            let _ = std::fs::remove_dir_all(dir);
        }
    }
}

/// `None` when a library variable is set in this environment: the variable
/// wins over the shared folder, so these tests would test the variable.
fn places(tag: &str) -> Option<Places> {
    let lock = ONE_AT_A_TIME.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let vars = [machine::store::ENV_VAR, post_store::ENV_VAR, fixture_library::ENV_VAR, cut_recipe::ENV_VAR];
    if let Some(set) = vars.iter().find(|v| std::env::var_os(**v).is_some()) {
        eprintln!("skipped: {set} is set and wins over the shared library folder");
        return None;
    }
    let base = std::env::temp_dir().join(format!("camcraft-8278-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let (root, cfg) = (base.join("shared"), base.join("cfg"));
    std::fs::create_dir_all(&root).expect("shared folder");
    std::fs::create_dir_all(&cfg).expect("config folder");
    shared_folder::set(None);
    Some(Places { root, prefs: cfg.join(prefs::FILE_NAME), _lock: lock })
}

/// A State that keeps its preferences in the test's file.
fn started(at: &Places) -> State {
    let mut s = State::new();
    s.load_prefs_from(at.prefs.clone());
    s
}

/// The program is closed and started again: the process forgets the
/// folder, and a new State reads the preferences file.
fn restarted(at: &Places) -> State {
    shared_folder::set(None);
    started(at)
}

/// A State with the shared folder set through its setter.
fn with_the_folder_set(at: &Places) -> State {
    let mut s = started(at);
    let said = s.set_shared_library_dir(Some(at.root.clone())).expect("a folder that exists is taken");
    assert!(said.contains("shared library folder is now"), "{said}");
    s
}

fn fixture(name: &str) -> fixture_library::FixtureEntry {
    let p = |x: f64, y: f64, z: f64| Point3::new(x, y, z);
    let (lo, hi) = (p(0.0, 0.0, 0.0), p(100.0, 40.0, 30.0));
    let c = |i: usize| {
        p(if i & 1 == 0 { lo.x } else { hi.x }, if i & 2 == 0 { lo.y } else { hi.y }, if i & 4 == 0 { lo.z } else { hi.z })
    };
    let quads = [[0, 2, 3, 1], [4, 5, 7, 6], [0, 1, 5, 4], [2, 6, 7, 3], [0, 4, 6, 2], [1, 3, 7, 5]];
    let facets = quads
        .iter()
        .flat_map(|q| [Triangle::new(c(q[0]), c(q[1]), c(q[2])), Triangle::new(c(q[0]), c(q[2]), c(q[3]))])
        .collect();
    fixture_library::FixtureEntry {
        name: name.into(),
        note: None,
        datum: Location { pos: p(50.0, 0.0, 0.0), rot: IDENTITY_Q },
        facets,
        step_source: None,
        profile: None,
    }
}

fn recipe(name: &str) -> cut_recipe::CutRecipe {
    cut_recipe::CutRecipe {
        name: name.into(),
        tool: "EM-0600-4FL".into(),
        material: None,
        params: seed_params(OpType::Pocket.ordinal()),
        spindle_rpm: None,
    }
}

/// The text of a shipped machine: a file that the validator takes.
fn machine_text() -> String {
    let shipped = machines::builtins();
    machines::text_of(&shipped.first().expect("a shipped machine").source).expect("its text")
}

fn lists_the_machine(state: &State, file: &Path) -> bool {
    machines::enumerate(&state.world).iter().any(|e| matches!(&e.source, MachineSource::File(f) if f == file))
}

#[test]
fn the_machines_folder_follows_the_shared_folder_and_a_restart_keeps_it() {
    let Some(at) = places("machines") else { return };
    let s = with_the_folder_set(&at);
    let dir = machine::store::user_dir().expect("a machines folder");
    assert_eq!(dir, at.root.join("machines"));
    let file = machine::store::file_in(&dir, "shared mill").expect("a plain name");
    machine::store::save_text(&file, &machine_text()).expect("written to the shared folder");
    assert!(lists_the_machine(&s, &file), "the machine of the shared folder is read");
    let again = restarted(&at);
    assert_eq!(again.shared_library_dir(), Some(at.root.clone()), "a restart keeps the folder");
    assert_eq!(machine::store::user_dir(), Some(dir));
    assert!(lists_the_machine(&again, &file));
}

#[test]
fn the_posts_folder_follows_the_shared_folder_and_a_restart_keeps_it() {
    let Some(at) = places("posts") else { return };
    let _s = with_the_folder_set(&at);
    let dir = post_store::user_dir().expect("a posts folder");
    assert_eq!(dir, at.root.join("posts"));
    let source = posting::builtin_post_text("Fanuc").expect("the Fanuc built-in");
    let (file, _) = post_store::save(&dir, "shared-fanuc.cps", source, false).expect("written to the shared folder");
    assert_eq!(post_store::user_files(&dir).expect("the folder is read"), std::slice::from_ref(&file));
    let _again = restarted(&at);
    let dir = post_store::user_dir().expect("a posts folder");
    assert_eq!(dir, at.root.join("posts"), "a restart keeps the folder");
    assert_eq!(post_store::user_files(&dir).expect("the folder is read"), [file]);
}

#[test]
fn the_fixture_library_follows_the_shared_folder_and_a_restart_keeps_it() {
    let Some(at) = places("fixtures") else { return };
    let s = with_the_folder_set(&at);
    let path = s.fixture_library_path().expect("a library file");
    assert_eq!(path, fixture_library::library_path(&at.root.join("fixtures")));
    fixture_library::add_entries(&path, vec![fixture("shared vise")], false).expect("written to the shared folder");
    let again = restarted(&at);
    let path = again.fixture_library_path().expect("a library file");
    assert_eq!(path, fixture_library::library_path(&at.root.join("fixtures")), "a restart keeps the folder");
    let names: Vec<String> = fixture_library::load(&path).expect("read").into_iter().map(|e| e.name).collect();
    assert_eq!(names, ["shared vise"]);
}

#[test]
fn the_recipe_library_follows_the_shared_folder_and_a_restart_keeps_it() {
    let Some(at) = places("recipes") else { return };
    let _s = with_the_folder_set(&at);
    let dir = cut_recipe::user_dir().expect("a recipes folder");
    assert_eq!(dir, at.root.join("recipes"));
    cut_recipe::add(&cut_recipe::library_path(&dir), recipe("shared pocket"), false).expect("written to the shared folder");
    let _again = restarted(&at);
    let dir = cut_recipe::user_dir().expect("a recipes folder");
    assert_eq!(dir, at.root.join("recipes"), "a restart keeps the folder");
    let found = cut_recipe::find(&cut_recipe::library_path(&dir), "shared pocket").expect("read");
    assert_eq!(found.name, "shared pocket");
}

#[test]
fn a_shared_folder_that_is_gone_is_named_and_nothing_is_written() {
    let Some(at) = places("gone") else { return };
    let s = with_the_folder_set(&at);
    let fixtures = s.fixture_library_path().expect("a library file");
    assert!(fixtures.starts_with(&at.root), "the test writes only in its own folder: {}", fixtures.display());
    fixture_library::add_entries(&fixtures, vec![fixture("shared vise")], false).expect("the start state");
    // The drive is not connected: the folder and all in it are not there.
    std::fs::remove_dir_all(&at.root).expect("the folder goes away");
    let named = |why: String| {
        assert!(why.contains("shared library folder") && why.contains("is not available"), "{why}");
        assert!(why.contains(&at.root.display().to_string()), "the folder is named: {why}");
    };
    named(fixture_library::load(&fixtures).expect_err("not the empty library").to_string());
    named(fixture_library::add_entries(&fixtures, vec![fixture("new")], false).expect_err("not written").to_string());
    let recipes = cut_recipe::library_path(&cut_recipe::user_dir().expect("a recipes folder"));
    named(cut_recipe::load(&recipes).expect_err("not the empty library").to_string());
    named(cut_recipe::add(&recipes, recipe("new"), false).expect_err("not written").to_string());
    let machine = machine::store::file_in(&machine::store::user_dir().expect("a machines folder"), "new").expect("a plain name");
    named(machine::store::save_text(&machine, &machine_text()).expect_err("not written").to_string());
    let posts = post_store::user_dir().expect("a posts folder");
    let source = posting::builtin_post_text("Fanuc").expect("the Fanuc built-in");
    named(post_store::save(&posts, "new.cps", source, false).expect_err("not written"));
    assert!(!at.root.exists(), "nothing made the folder again, so nothing was written");
    // A library outside the shared folder is not held up.
    let own = at.prefs.with_file_name("own.camrecipes");
    cut_recipe::add(&own, recipe("local"), false).expect("a file elsewhere is written");
}

#[test]
fn a_place_that_is_not_a_folder_is_refused_by_name_and_the_old_one_stays() {
    let Some(at) = places("refused") else { return };
    let mut s = with_the_folder_set(&at);
    let why = s.set_shared_library_dir(Some(at.root.join("missing"))).expect_err("refused");
    assert!(why.contains("shared library folder not changed") && why.contains("not a folder that exists"), "{why}");
    let why = s.set_shared_library_dir(Some(PathBuf::from("relative/folder"))).expect_err("refused");
    assert!(why.contains("not an absolute path"), "{why}");
    assert_eq!(s.shared_library_dir(), Some(at.root.clone()), "the old place stays");
    assert_eq!(prefs::load(&at.prefs).0.shared_library_dir, Some(at.root.to_string_lossy().into_owned()));
    let said = s.set_shared_library_dir(None).expect("back to the defaults");
    assert!(said.contains("default folders"), "{said}");
    assert_eq!(prefs::load(&at.prefs).0.shared_library_dir, None);
    assert_ne!(fixture_library::user_dir(), Some(at.root.join("fixtures")));
}

#[test]
fn cancel_of_the_settings_window_takes_the_folder_back() {
    let Some(at) = places("cancel") else { return };
    let mut s = started(&at);
    let opened = s.take_snapshot();
    s.set_shared_library_dir(Some(at.root.clone())).expect("set after the window took its snapshot");
    assert!(!s.matches(&opened), "the window has a change to keep or take back");
    s.restore(&opened).expect("Cancel");
    assert_eq!(s.shared_library_dir(), None, "Cancel takes the folder back");
    assert_eq!(prefs::load(&at.prefs).0.shared_library_dir, None, "and the file says the same");
    assert!(s.matches(&opened));
}
