//! #9295: a cut recipe of a Drill that states its chip-break retract is
//! library version 4. A reader of versions 1 to 3 ignores the key, so it
//! would apply the recipe with the control's own hop: it must refuse the
//! file by its version. Every other recipe keeps the version it had.
//! Gate map: covers camcraft_app::cut_recipe, camcraft_app::project
//! (chip_break_version) and camcraft_app::commands (ApplyCutRecipe).
//! Provenance: our own recipe format; common::solid_part's drilled plate.

use super::common::solid_part::{circle, plate, rect};
use super::*;
use camcraft_app::cl::ChipBreak;
use camcraft_app::commands::{EditOperationParams, ImportModel};
use camcraft_app::drilling::{CycleChoice, Hole};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::Mesh;
use camcraft_app::operation::{OpType, seed_params};

const DRILL: &str = "DR-0600";

fn drill(retract: Option<f64>) -> OpParams {
    let mut p = seed_params(OpType::Drill.ordinal());
    if let OpParams::Drill { cycle, peck, chip_break, bottom_z, top_z, clearance_z, .. } = &mut p {
        *cycle = CycleChoice::Peck;
        *peck = 3.0;
        *chip_break = ChipBreak { retract };
        *bottom_z = Some(Height::fixed(2.0));
        *top_z = Height::fixed(22.0);
        *clearance_z = Height::fixed(40.0);
    }
    p
}

fn row(name: &str, params: OpParams, spindle_rpm: Option<f64>) -> CutRecipe {
    CutRecipe { name: name.into(), tool: DRILL.into(), material: None, params, spindle_rpm }
}

fn floor_face() -> OpParams {
    let mut p = face_params();
    if let OpParams::Face { floor_stock, .. } = &mut p {
        *floor_stock = 0.2;
    }
    p
}

/// One recipe for each library version, each with the version it needs.
fn ladder() -> [(CutRecipe, u64); 4] {
    [
        (row("Plain peck", drill(None), None), 1),
        (row("Floor", floor_face(), None), 2),
        (row("Speed", drill(None), Some(2000.0)), 3),
        (row("Short chips", drill(Some(0.2)), None), 4),
    ]
}

fn version(text: &str) -> u64 {
    let doc: Value = serde_json::from_str(text).expect("recipe JSON");
    doc["version"].as_u64().expect("version")
}

fn text_of(recipes: &[CutRecipe]) -> String {
    cut_recipe::to_text(recipes).expect("write")
}

#[test]
fn only_a_stated_retract_writes_version_four() {
    for (recipe, needs) in ladder() {
        let text = text_of(std::slice::from_ref(&recipe));
        assert_eq!(version(&text), needs, "{}", recipe.name);
        assert_eq!(text.contains("chip_break_retract"), needs == 4, "no key when none is stated: {text}");
    }
    // The retract with a spindle speed beside it: the higher number, not the last one asked.
    assert_eq!(version(&text_of(&[row("Both", drill(Some(0.2)), Some(2000.0))])), 4);
}

#[test]
fn the_highest_recipe_versions_a_mixed_library_in_any_order() {
    for top in 1..=4 {
        let (mut rows, needs): (Vec<_>, Vec<_>) = ladder().into_iter().take(top).unzip();
        for _ in 0..top {
            assert_eq!(Some(version(&text_of(&rows))), needs.iter().max().copied(), "{rows:?}");
            rows.rotate_left(1);
        }
    }
}

#[test]
fn a_library_with_a_stated_retract_round_trips_byte_for_byte() {
    let rows = ladder().map(|(r, _)| r);
    let text = text_of(&rows);
    let back = cut_recipe::parse(&text).expect("read version 4");
    assert_eq!(back, rows);
    assert_eq!(text_of(&back), text);
}

#[test]
fn the_library_file_steps_back_when_the_last_stated_retract_is_deleted() {
    let dir = std::env::temp_dir().join(format!("camcraft-recipes-9295-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let path = cut_recipe::library_path(&dir);
    let saved = || std::fs::read_to_string(&path).expect("library");
    cut_recipe::add(&path, row("Plain peck", drill(None), None), false).expect("add");
    let before = saved();
    assert_eq!(version(&before), 1);
    cut_recipe::add(&path, row("Short chips", drill(Some(0.2)), None), false).expect("add");
    assert_eq!(version(&saved()), 4);
    cut_recipe::remove(&path, "Short chips").expect("delete");
    assert_eq!(saved(), before, "the library it was, byte for byte");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The recipe is saved before a hole is picked (saved holes belong to their part, so such a
/// recipe is refused on apply), and the holes are picked on the operation that it made.
#[test]
fn an_applied_recipe_makes_the_stated_hop_again() {
    let (world, mut history) = job();
    let mut facets = Vec::new();
    plate(&rect(-30.0, -30.0, 30.0, 30.0), Some((&circle((0.0, 0.0), 4.0, 48), 0.0)), 0.0, 20.0, &mut facets);
    history.execute(&world, ImportModel::from_mesh("plate", Mesh::from_facets(facets)));
    let tool = catalog().into_iter().find(|(n, _)| *n == DRILL).map(|(_, t)| t).expect("catalog drill");
    history.execute(&world, AddTool::new(&world, DRILL, tool).expect("drill"));
    let plate = || SrcRef::Entity("plate".into());
    let params_of = |name: &str| {
        let e = model::find_by_name(&world, name).expect("operation");
        model::operation_of(&world, &e).expect("operation").params
    };
    let picked = |mut p: OpParams| {
        if let OpParams::Drill { holes, .. } = &mut p {
            *holes = vec![Hole { xy: Point2::new(0.0, 0.0), radius: 4.0, entry_z: 20.0, floor_z: 0.0, through: false, stepped: false }];
        }
        p
    };
    for (name, retract) in [("Fixed", None), ("D1", Some(0.2))] {
        history.execute(&world, CreateOperation::new(&world, name, DRILL, plate(), drill(retract)).expect("create"));
    }
    let recipe = CutRecipe::capture(&world, "D1", "Short chips").expect("capture");
    let back = cut_recipe::parse(&text_of(&[recipe])).expect("read");
    history.execute(&world, ApplyCutRecipe::new(&world, &back[0], "D2", plate()).expect("apply"));
    let [fixed, d1, d2] = ["Fixed", "D1", "D2"].map(|name| {
        history.execute(&world, EditOperationParams::new(&world, name, picked(params_of(name))).expect("pick the hole"));
        history.execute(&world, GenerateOperation::new(&world, name).expect("generate"));
        let e = model::find_by_name(&world, name).expect("operation");
        model::toolpath_of(&world, &e).expect("a generated path").path.moves.clone()
    });
    assert_eq!(d2, d1, "the saved retract makes the same chain");
    assert_ne!(d2, fixed, "another chain than with none stated");
}
