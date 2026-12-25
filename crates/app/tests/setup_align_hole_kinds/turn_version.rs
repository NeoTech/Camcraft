//! #8636: a new version of a part (`UpdateModel`) can hold its shape turned.
//! The direction of a pattern folder stays where it was, as after a turn of
//! the part (#8412), so the folder asks for a review of the direction. A turn
//! cannot be read safely from a new mesh, so each new shape asks.
//! Provenance: the steps of the issue, over the plate of the parent suite.
use super::turn_pattern::{assert_held, notes, patterned};
use super::*;
use camcraft_app::commands::turn_places::DIRECTION;
use camcraft_app::commands::{MarkOperationReviewed, UpdateModel};
use camcraft_app::project::{open, save_text};

/// The plate turned about Z through its centre (the origin), by `deg`.
fn turned(deg: f64) -> Vec<Triangle> {
    let rot = setup_align::rotation_from_angles([0.0, 0.0, deg]).expect("turn");
    moved(target(), Point3::new(0.0, 0.0, 0.0), rot)
}

fn update(world: &World, h: &mut History, name: &str, tris: Vec<Triangle>) {
    h.execute(world, UpdateModel::new(world, name, Mesh::from_facets(tris)).expect("the new version"));
}

/// The steps of the issue: on `main` both turns posted with no note, and the
/// hole that was at X-20 is at X20 in the version turned by 180.
#[test]
fn a_new_version_with_the_shape_turned_holds_its_pattern_folder() {
    for deg in [90.0, 180.0] {
        let (world, mut h, _) = patterned(2);
        assert!(notes(&world, "Cut").is_empty(), "{deg}: no note before the new version");
        update(&world, &mut h, "part", turned(deg));
        assert_held(&world, &mut h, &format!("a new version turned by {deg}"));
        // The user states that the direction is right: the note goes.
        h.execute(&world, MarkOperationReviewed::new(&world, "Cut").expect("a note, not a refusal"));
        assert!(notes(&world, "Cut").is_empty(), "{deg}: reviewed");
        // Undo of the review and of the new version: the old shape asks nothing.
        assert!(h.undo(&world) && h.undo(&world) && h.undo(&world), "{deg}: the review, the path and the version");
        assert!(notes(&world, "Cut").is_empty(), "{deg}: undo removes the hold");
    }
}

/// The note stays in a saved file and goes only with a review there.
#[test]
fn the_note_of_a_new_version_stays_in_the_file() {
    let (world, mut h, _) = patterned(2);
    update(&world, &mut h, "part", turned(90.0));
    let read = new_world();
    open(&read, &save_text(&world).expect("save")).expect("open");
    assert_eq!(notes(&read, "Cut"), [DIRECTION], "the file keeps the hold");
    let mut h = History::default();
    h.execute(&read, MarkOperationReviewed::new(&read, "Cut").expect("reviewed"));
    let again = new_world();
    open(&again, &save_text(&read).expect("save")).expect("open");
    assert!(notes(&again, "Cut").is_empty(), "the file keeps the review");
}

/// The same shape again and a folder with one copy ask nothing, as after a
/// turn.
#[test]
fn a_new_version_that_moves_no_member_asks_nothing() {
    let (world, mut h, _) = patterned(2);
    update(&world, &mut h, "part", target());
    assert!(notes(&world, "Cut").is_empty(), "the same shape");
    let (world, mut h, _) = patterned(1);
    update(&world, &mut h, "part", turned(90.0));
    assert!(notes(&world, "Cut").is_empty(), "one copy is the member itself");
}

/// A new version of a fixture asks as its turn does (#8605, `Changes::model`):
/// a tagged body can be the part, so it asks; a plate that CamCraft made asks
/// only when an operation cuts it.
#[test]
fn a_new_version_of_a_fixture_asks_as_its_turn_does() {
    use camcraft_app::commands::{InsertPlate, PlatePlacement, TagFixture, UntagFixture};
    let (world, mut h, _) = patterned(2);
    h.execute(&world, TagFixture::new(&world, "part", None).expect("the part is a fixture now"));
    update(&world, &mut h, "part", turned(180.0));
    h.execute(&world, UntagFixture::new(&world, "part").expect("a part again"));
    assert_held(&world, &mut h, "a new version turned by 180 while the part was a fixture");

    let (world, mut h, _) = patterned(2);
    h.execute(&world, ImportModel::from_mesh("vise", Mesh::from_facets(moved(target(), Point3::new(200.0, 0.0, 0.0), [0.0, 0.0, 0.0, 1.0]))));
    h.execute(&world, TagFixture::new(&world, "vise", None).expect("a fixture"));
    update(&world, &mut h, "vise", turned(90.0));
    assert_eq!(notes(&world, "Cut"), [DIRECTION], "an imported body can be a part: once too many here, as after its turn");

    for cut in [false, true] {
        let (world, mut h, _) = patterned(2);
        let p = camcraft_app::plate::preset("300 x 300 mm").expect("preset").params();
        let at = Location { pos: Point3::new(-150.0, -150.0, -50.0), ..Default::default() };
        let cmd = InsertPlate::new(&world, &p, None, PlatePlacement::At(at)).expect("plate");
        let plate = cmd.name().to_owned();
        h.execute(&world, cmd);
        if cut {
            // No command makes an operation on a plate: a file can hold one.
            let e = model::find_by_name(&world, "Cut").expect("op");
            let op = model::operation_of(&world, &e).expect("params");
            e.entity_view(&world).set(camcraft_app::schema::Operation { src: SrcRef::Entity(plate.clone()), ..op });
        }
        update(&world, &mut h, &plate, turned(90.0));
        let want: &[&str] = if cut { &[DIRECTION] } else { &[] };
        assert_eq!(notes(&world, "Cut"), want, "a plate that an operation cuts={cut}");
    }
}

/// A new shape of a part asks for each folder, as a turn of a part does: the
/// folder can hold no member of that part now and get one later.
#[test]
fn a_folder_with_a_member_of_another_part_remembers_the_new_version() {
    use super::turn_pattern::regroup;
    let (world, mut h, folder) = patterned(2);
    h.execute(&world, ImportModel::from_mesh("other", Mesh::from_facets(moved(target(), Point3::new(200.0, 0.0, 0.0), [0.0, 0.0, 0.0, 1.0]))));
    let (p, tool) = params(OpType::Drill);
    detected(&world, &mut h, "Other", tool, &SrcRef::Entity("other".into()), p).expect("holes of the other part");
    regroup(&world, &mut h, &folder, &["Other"]);
    update(&world, &mut h, "part", turned(180.0));
    assert_eq!(notes(&world, "Other"), [DIRECTION], "a new version of a part asks for each folder: once too many here");
    regroup(&world, &mut h, &folder, &["Other", "Cut"]);
    for op in ["Cut", "Other"] {
        assert_eq!(notes(&world, op), [DIRECTION], "{op}: the new version asks for each member");
    }
}

/// A copy of the operation from before the new version goes into the folder.
#[test]
fn an_operation_that_is_pasted_into_the_folder_after_the_new_version_is_held() {
    use super::turn_pattern::regroup;
    use camcraft_app::commands::PasteOperation;
    use camcraft_app::commands::turn_places::Places;
    let (world, mut h, folder) = patterned(2);
    let mut op = model::operation_of(&world, &model::find_by_name(&world, "Cut").unwrap()).unwrap();
    let places = Places::copy(&world, &op);
    update(&world, &mut h, "part", turned(180.0));
    let mut carried = Vec::new();
    places.place(&world, "Pasted", &mut op, &mut carried).expect("the places of the copy");
    h.execute(&world, PasteOperation::new(&world, "Pasted", op, carried).expect("paste"));
    assert!(notes(&world, "Pasted").is_empty(), "not in the folder yet");
    regroup(&world, &mut h, &folder, &["Pasted"]);
    assert_eq!(notes(&world, "Pasted"), [DIRECTION]);
}

/// A Drill on the hole at X-20 of a `FromModel` stock copy of the part, in a
/// row X x2 folder.
fn patterned_stock() -> (World, History) {
    use camcraft_app::commands::{CreatePatternFolder, SetStock};
    use camcraft_app::schema::PatternOrder;
    use camcraft_app::stock::StockShape;
    let (p, tool) = params(OpType::Drill);
    let (world, mut h) = document(Case::Baked, tool);
    let from_model = StockShape::FromModel { source: "part".into() };
    h.execute(&world, SetStock::new(&world, from_model, Default::default()).expect("stock copy of the part"));
    detected(&world, &mut h, "Cut", tool, &SrcRef::Stock, p).expect("holes of the stock copy");
    let entity = model::find_by_name(&world, "Cut").expect("op");
    let mut op = model::operation_of(&world, &entity).expect("params");
    let OpParams::Drill { holes, .. } = &mut op.params else { panic!("expected Drill") };
    holes.retain(|q| q.xy.x < 0.0);
    assert_eq!(holes.len(), 1, "the hole at X-20");
    h.execute(&world, EditOperationParams::new(&world, "Cut", op.params).expect("one hole"));
    let kind = super::turn_pattern::row([1.0, 0.0, 0.0], 2);
    let folder = CreatePatternFolder::new(&world, &kind, PatternOrder::ByTool, &["Cut".into()]).expect("folder");
    h.execute(&world, folder);
    assert!(notes(&world, "Cut").is_empty(), "no note before the new version");
    (world, h)
}

/// A member that cuts a `FromModel` stock copy of the part: a version turned
/// by 180 holds the folder, and the same shape again asks nothing.
#[test]
fn a_new_version_holds_a_folder_whose_member_cuts_a_stock_copy() {
    let (world, mut h) = patterned_stock();
    update(&world, &mut h, "part", target());
    assert!(notes(&world, "Cut").is_empty(), "the same shape in the model and in the copy");
    update(&world, &mut h, "part", turned(180.0));
    assert_held(&world, &mut h, "a stock copy turned by 180");
}

/// The pre-check of #8754: the stock copy holds the old plate, and the model
/// of that name is already the turned plate (#7475: a delete and a new import
/// between them). The new version is the model again, but the copy turns.
#[test]
fn a_stock_copy_with_another_shape_than_its_model_asks() {
    use camcraft_app::commands::DeleteEntity;
    let (world, mut h) = patterned_stock();
    h.execute(&world, DeleteEntity::new(&world, "part").expect("delete the part"));
    h.execute(&world, ImportModel::from_mesh("part", Mesh::from_facets(turned(180.0))));
    assert!(notes(&world, "Cut").is_empty(), "the copy has not changed yet");
    update(&world, &mut h, "part", turned(180.0));
    assert_held(&world, &mut h, "the copy changes from the old plate to the turned one");
}

/// The pre-check of #8754: the folder remembers the new version, whatever its
/// members are, so a member that was out of it then is held when it is back.
#[test]
fn a_member_that_was_out_of_the_folder_during_the_new_version_is_held_when_it_is_back() {
    use super::turn_pattern::regroup;
    let (world, mut h, folder) = patterned(2);
    regroup(&world, &mut h, &folder, &[]);
    update(&world, &mut h, "part", turned(180.0));
    regroup(&world, &mut h, &folder, &["Cut"]);
    assert_held(&world, &mut h, "back in the folder after the new version");
}
