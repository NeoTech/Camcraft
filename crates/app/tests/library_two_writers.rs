//! #8278: two writers of one user library file keep both entries. Each
//! library edit (fixtures, cut recipes, tool components) reads the file,
//! changes one entry and writes the whole file. Here a second writer saves
//! after the first one read the file and before it writes: the first
//! writer sees that the file changed, reads it again and adds its entry to
//! the new content. Before #8278 the first writer wrote its old content
//! and the entry of the second writer was gone.
//!
//! Gate map: covers app::library_write, app::fixture_library::store,
//! app::cut_recipe::store, app::component_library::store.
//! Provenance: our own tests over our own library files; the second
//! writer is played through `library_write::before_next_swap`.

use std::path::{Path, PathBuf};

use camcraft_app::component_library::{LibraryComponent, store as components};
use camcraft_app::cut_recipe::{self, CutRecipe};
use camcraft_app::fixture_library::{self, FixtureEntry};
use camcraft_app::geometry::{IDENTITY_Q, Point3, Triangle};
use camcraft_app::library_write;
use camcraft_app::operation::{OpType, seed_params};
use camcraft_app::schema::Location;
use camcraft_tools::component::{ComponentKind, ToolComponent};
use camcraft_tools::component_geometry::{ComponentBody, ComponentGeometry};
use camcraft_tools::connection_code::ConnectionCode;
use camcraft_tools::spun::SpunPoint;

fn folder(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("camcraft-8278-writers-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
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
    let path = fixture_library::library_path(&folder("fixtures"));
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
    let path = cut_recipe::library_path(&folder("recipes"));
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
    let path = components::library_path(&folder("components"));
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
    let path = cut_recipe::library_path(&folder("refused"));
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
