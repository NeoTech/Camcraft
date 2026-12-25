//! #8278: two writers of one user library file keep both entries. Each
//! library edit (fixtures, cut recipes, tool components) reads the file,
//! changes one entry and writes the whole file. Here a second writer saves
//! after the first one read the file and before it writes: the first
//! writer sees that the file changed, reads it again and adds its entry to
//! the new content. Before #8278 the first writer wrote its old content
//! and the entry of the second writer was gone.
//!
//! An edit works on the content that is compared before the write, not
//! on a second read of the file. And the save of a machine file or a post
//! file stages its temp file under a name of its own, so two PCs with one
//! process number and one thread number do not write the same temp file.
//!
//! Gate map: covers app::library_write, app::fixture_library::store,
//! app::cut_recipe::store, app::component_library::store,
//! app::machine::store, app::post_store.
//! Provenance: our own tests over our own library files; the second
//! writer is played through `library_write::before_next_swap` and
//! `library_write::after_next_read`.

use std::path::Path;

use camcraft_app::component_library::{LibraryComponent, store as components};
use camcraft_app::cut_recipe::{self, CutRecipe};
use camcraft_app::fixture_library::{self, FixtureEntry};
use camcraft_app::geometry::{IDENTITY_Q, Point3, Triangle};
use camcraft_app::library_write;
use camcraft_app::machine::{library as machines, store as machine_store};
use camcraft_app::operation::{OpType, seed_params};
use camcraft_app::schema::Location;
use camcraft_app::{post_store, posting};
use camcraft_tools::component::{ComponentKind, ToolComponent};
use camcraft_tools::component_geometry::{ComponentBody, ComponentGeometry};
use camcraft_tools::connection_code::ConnectionCode;
use camcraft_tools::spun::SpunPoint;

/// A folder of one test; it is removed when the test ends.
fn folder(tag: &str) -> tempfile::TempDir {
    tempfile::Builder::new().prefix(&format!("camcraft-8278-writers-{tag}-")).tempdir().expect("a temp folder")
}

/// No temp file of a writer is left beside the library file.
fn only_the_library_is_in(dir: &Path) {
    let names: Vec<_> = std::fs::read_dir(dir).expect("folder").flatten().map(|e| e.file_name()).collect();
    assert_eq!(names.len(), 1, "{names:?}");
}

fn fixture(name: &str) -> FixtureEntry {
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
    FixtureEntry {
        name: name.into(),
        note: None,
        datum: Location { pos: p(50.0, 0.0, 0.0), rot: IDENTITY_Q },
        facets,
        step_source: None,
        profile: None,
    }
}

fn recipe(name: &str) -> CutRecipe {
    CutRecipe {
        name: name.into(),
        tool: "EM-0600-4FL".into(),
        material: None,
        params: seed_params(OpType::Pocket.ordinal()),
        spindle_rpm: None,
    }
}

fn component(id: &str) -> LibraryComponent {
    let code = |text: &str| ConnectionCode::parse(text).expect("connection code");
    let kind = ComponentKind::AdaptiveItem { mcs: code("BT40"), csw: code("CYL 20") };
    let c = ToolComponent::new(id, id, kind).expect("holder");
    let at = SpunPoint::line;
    let body = ComponentBody::new(vec![at(0.0, 0.0), at(0.0, 25.0), at(50.0, 25.0), at(50.0, 0.0)], -50.0).expect("body");
    LibraryComponent::new(c, ComponentGeometry::axial("CSW", 50.0, Some(body)).expect("geometry"))
}

#[test]
fn two_writers_of_the_fixture_library_keep_both_entries() {
    let path_home = folder("fixtures");
    let path = fixture_library::library_path(path_home.path());
    fixture_library::add_entries(&path, vec![fixture("start")], false).expect("the start state");
    let other = path.clone();
    library_write::before_next_swap(move || {
        fixture_library::add_entries(&other, vec![fixture("second PC")], false).expect("the second writer");
    });
    fixture_library::add_entries(&path, vec![fixture("first PC")], false).expect("the first writer");
    // The fixture file keeps its entries in the order of their names.
    let names: Vec<String> = fixture_library::load(&path).expect("library").into_iter().map(|e| e.name).collect();
    assert_eq!(names, ["first PC", "second PC", "start"], "both entries are kept");
    only_the_library_is_in(path.parent().expect("folder"));
}

#[test]
fn two_writers_of_the_recipe_library_keep_both_entries() {
    let path_home = folder("recipes");
    let path = cut_recipe::library_path(path_home.path());
    cut_recipe::add(&path, recipe("start"), false).expect("the start state");
    let other = path.clone();
    library_write::before_next_swap(move || {
        cut_recipe::add(&other, recipe("second PC"), false).expect("the second writer");
    });
    cut_recipe::add(&path, recipe("first PC"), false).expect("the first writer");
    let names: Vec<String> = cut_recipe::load(&path).expect("library").into_iter().map(|r| r.name).collect();
    assert_eq!(names, ["start", "second PC", "first PC"], "both entries are kept");
    only_the_library_is_in(path.parent().expect("folder"));
}

#[test]
fn two_writers_of_the_component_library_keep_both_entries() {
    let path_home = folder("components");
    let path = components::library_path(path_home.path());
    components::put(&path, component("start")).expect("the start state");
    let other = path.clone();
    library_write::before_next_swap(move || {
        components::put(&other, component("second-pc")).expect("the second writer");
    });
    components::put(&path, component("first-pc")).expect("the first writer");
    let ids: Vec<String> =
        components::load(&path).expect("library").iter().map(|e| e.component.id().to_owned()).collect();
    assert_eq!(ids, ["start", "second-pc", "first-pc"], "both entries are kept");
    only_the_library_is_in(path.parent().expect("folder"));
}

/// The second writer deleted the entry that the first one deletes too: the
/// first one reads again and says that the entry is not there, and writes
/// nothing over the second writer's file.
#[test]
fn an_edit_that_no_longer_applies_to_the_new_content_is_refused_by_name() {
    let path_home = folder("refused");
    let path = cut_recipe::library_path(path_home.path());
    cut_recipe::add(&path, recipe("start"), false).expect("the start state");
    cut_recipe::add(&path, recipe("old"), false).expect("the start state");
    let other = path.clone();
    library_write::before_next_swap(move || {
        cut_recipe::remove(&other, "old").expect("the second writer");
        cut_recipe::add(&other, recipe("second PC"), false).expect("the second writer");
    });
    let why = cut_recipe::remove(&path, "old").expect_err("the entry is gone already").to_string();
    assert!(why.contains("no cut recipe 'old'"), "{why}");
    let names: Vec<String> = cut_recipe::load(&path).expect("library").into_iter().map(|r| r.name).collect();
    assert_eq!(names, ["start", "second PC"], "the second writer's file stands");
}

/// The second writer adds an entry right after the first one read the
/// file, and deletes it again before the first one compares. The file then
/// holds what the first writer read, so its write goes on. It must be made
/// from the content that was read: a second read between the two saves of
/// the other PC would bring the deleted entry back.
#[test]
fn an_edit_is_made_from_the_content_that_is_compared() {
    let fixtures_home = folder("compared-fixtures");
    let fixtures = fixture_library::library_path(fixtures_home.path());
    fixture_library::add_entries(&fixtures, vec![fixture("start")], false).expect("the start state");
    let (adds, deletes) = (fixtures.clone(), fixtures.clone());
    library_write::after_next_read(move || {
        fixture_library::add_entries(&adds, vec![fixture("deleted again")], false).expect("the second writer adds");
        library_write::before_next_swap(move || {
            fixture_library::delete_entry(&deletes, "deleted again").expect("the second writer deletes");
        });
    });
    fixture_library::add_entries(&fixtures, vec![fixture("first PC")], false).expect("the first writer");
    let names: Vec<String> = fixture_library::load(&fixtures).expect("library").into_iter().map(|e| e.name).collect();
    assert_eq!(names, ["first PC", "start"], "the deleted entry does not come back");

    let recipes_home = folder("compared-recipes");
    let recipes = cut_recipe::library_path(recipes_home.path());
    cut_recipe::add(&recipes, recipe("start"), false).expect("the start state");
    let (adds, deletes) = (recipes.clone(), recipes.clone());
    library_write::after_next_read(move || {
        cut_recipe::add(&adds, recipe("deleted again"), false).expect("the second writer adds");
        library_write::before_next_swap(move || cut_recipe::remove(&deletes, "deleted again").expect("the second writer deletes"));
    });
    cut_recipe::add(&recipes, recipe("first PC"), false).expect("the first writer");
    let names: Vec<String> = cut_recipe::load(&recipes).expect("library").into_iter().map(|r| r.name).collect();
    assert_eq!(names, ["start", "first PC"], "the deleted entry does not come back");

    let parts_home = folder("compared-components");
    let parts = components::library_path(parts_home.path());
    components::put(&parts, component("start")).expect("the start state");
    let (adds, deletes) = (parts.clone(), parts.clone());
    library_write::after_next_read(move || {
        components::put(&adds, component("deleted-again")).expect("the second writer adds");
        library_write::before_next_swap(move || components::delete(&deletes, "deleted-again").expect("the second writer deletes"));
    });
    components::put(&parts, component("first-pc")).expect("the first writer");
    let ids: Vec<String> = components::load(&parts).expect("library").iter().map(|e| e.component.id().to_owned()).collect();
    assert_eq!(ids, ["start", "first-pc"], "the deleted entry does not come back");
}

/// Before #8278 the temp file of a machine save and of a post save had the
/// process number and the thread number in its name, and two PCs can have
/// the same two numbers. Here that name is taken by a folder: a save that
/// still used it would fail. The save has a name of its own, so it works,
/// and it leaves no temp file behind.
#[test]
fn a_machine_save_and_a_post_save_do_not_use_the_temp_name_of_the_thread() {
    let home = folder("temp-names");
    let dir = home.path().to_path_buf();
    let block = |target: &Path| {
        let taken = machine_store::temp_path_for(target).expect("the temp name of this thread");
        std::fs::create_dir_all(&taken).expect("the name is taken");
        taken
    };
    let shipped = machines::builtins();
    let text = machines::text_of(&shipped.first().expect("a shipped machine").source).expect("its text");
    let machine = machine_store::file_in(&dir, "shared mill").expect("a plain name");
    let post = post_store::file_in(&dir, "shared-fanuc.cps").expect("a plain name");
    let taken = [block(&machine), block(&post)];
    machine_store::save_text(&machine, &text).expect("the machine is saved under a temp name of its own");
    let source = posting::builtin_post_text("Fanuc").expect("the Fanuc built-in");
    assert_eq!(post_store::save(&dir, "shared-fanuc.cps", source, false), Ok((post.clone(), false)), "a new post");
    assert_eq!(post_store::save(&dir, "shared-fanuc.cps", source, true), Ok((post.clone(), true)), "a replaced post");
    for name in &taken {
        std::fs::remove_dir(name).expect("the taken name was not touched");
    }
    let mut left: Vec<_> = std::fs::read_dir(&dir).expect("folder").flatten().map(|e| e.path()).collect();
    left.sort();
    assert_eq!(left, [machine, post], "no temp file is left");
}

/// Not each file system makes a hard link (FAT, exFAT, some network
/// drives). A new post then claims its name with an empty new file and is
/// renamed over it, and a name that is taken is still refused and not
/// written over.
#[test]
fn a_new_post_is_saved_on_a_drive_without_hard_links_and_never_replaces_a_file() {
    let home = folder("no-hard-links");
    let source = posting::builtin_post_text("Fanuc").expect("the Fanuc built-in");
    machine_store::fail_next_link();
    let saved = post_store::save(home.path(), "new-post.cps", source, false);
    let post = home.path().join("new-post.cps");
    assert_eq!(saved, Ok((post.clone(), false)), "the post is saved without the link");
    assert_eq!(std::fs::read_to_string(&post).expect("the post"), source, "the whole script");
    only_the_library_is_in(home.path());

    std::fs::write(&post, "the post of the other PC").expect("a post of that name");
    machine_store::fail_next_link();
    let why = post_store::save(home.path(), "new-post.cps", source, false).expect_err("the name is taken");
    assert!(why.contains("already exists") && why.contains("overwrite"), "{why}");
    assert_eq!(std::fs::read_to_string(&post).expect("the post"), "the post of the other PC", "not written over");
    only_the_library_is_in(home.path());
}

/// On such a drive no part of a post is under its final name at any time:
/// a part of a script can load and post without its end. A reader sees an
/// empty file or the whole post. A publish that fails leaves nothing, and
/// it does not remove the post that the other PC saved in between.
#[test]
fn a_post_on_a_drive_without_hard_links_is_never_there_in_part() {
    let home = folder("never-in-part");
    let source = posting::builtin_post_text("Fanuc").expect("the Fanuc built-in");
    let post = home.path().join("new-post.cps");
    let save = || post_store::save(home.path(), "new-post.cps", source, false);

    let seen = std::rc::Rc::new(std::cell::RefCell::new(None));
    let reader = seen.clone();
    machine_store::fail_next_link();
    machine_store::after_next_claim(move |_, name| *reader.borrow_mut() = std::fs::read_to_string(name).ok());
    assert_eq!(save(), Ok((post.clone(), false)));
    assert_eq!(seen.borrow().as_deref(), Some(""), "before the rename the name holds an empty file, not a part");
    assert_eq!(std::fs::read_to_string(&post).expect("the post"), source, "after it, the whole script");
    std::fs::remove_file(&post).expect("removed for the next case");

    // The staged file is gone before the rename, as when the drive goes away.
    machine_store::fail_next_link();
    machine_store::after_next_claim(|staged, _| std::fs::remove_file(staged).expect("the staged file"));
    let why = save().expect_err("the rename failed");
    assert!(why.contains("new-post.cps") && why.contains("could not be put in its place"), "{why}");
    assert!(!why.contains("already exists") && !why.contains("overwrite"), "not the text of a taken name: {why}");
    assert_eq!(std::fs::read_dir(home.path()).expect("folder").count(), 0, "nothing is left, also no empty file");

    // The other PC saves the post with "overwrite" between the claim and the rename.
    machine_store::fail_next_link();
    machine_store::after_next_claim(|staged, name| {
        std::fs::remove_file(staged).expect("the staged file");
        std::fs::write(name, "the post of the other PC").expect("the save of the other PC");
    });
    save().expect_err("the rename failed");
    assert_eq!(std::fs::read_to_string(&post).expect("the post"), "the post of the other PC", "not removed");
    only_the_library_is_in(home.path());
}

/// The empty file that claims a name can stay when the drive goes away.
/// It is no post: the list gives it a problem, and its text is not read
/// for a selection or for a post, so no empty program comes out of it.
#[test]
fn an_empty_post_file_is_a_problem_and_is_not_read_as_a_post() {
    let home = folder("empty-post");
    let empty = home.path().join("claimed.cps");
    std::fs::write(&empty, "").expect("the empty file");
    let whole = home.path().join("whole.cps");
    std::fs::write(&whole, posting::builtin_post_text("Fanuc").expect("the Fanuc built-in")).expect("a post");

    let rows = post_store::user_rows(&[empty.clone(), whole.clone()]);
    let problem = rows[0]["problem"].as_str().expect("the empty file has a problem");
    assert!(problem.contains("claimed.cps") && problem.contains("empty (0 bytes)"), "{problem}");
    assert!(rows[1].get("problem").is_none(), "the whole post is a normal row: {}", rows[1]);

    let read = |p: &Path| camcraft_app::session_files::read_post(&p.display().to_string());
    let why = read(&empty).expect_err("an empty post file is not read").to_string();
    assert!(why.contains("empty (0 bytes)"), "{why}");
    assert!(read(&whole).is_ok(), "the whole post is read");
}
