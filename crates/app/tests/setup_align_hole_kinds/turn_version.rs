//! #8636: a new version of a part (`UpdateModel`) can hold its shape turned.
//! The direction of a pattern folder stays where it was, as after a turn of
//! the part (#8412), so the folder asks for a review of the direction. A turn
//! cannot be read safely from a new mesh, so each new shape asks.
//! Provenance: the steps of the issue, over the plate of the parent suite.
use super::turn_pattern::{notes, patterned};
use super::version_places::post;
use super::*;
use camcraft_app::commands::turn_places::{DIRECTION, VERSION};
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

/// The member asks for its own places too (#8811), and one review clears both.
fn assert_held(world: &World, h: &mut History, what: &str) {
    assert_eq!(notes(world, "Cut"), [VERSION, DIRECTION], "{what}");
    let why = post(world, h).expect_err("the copies are not on the part");
    assert!(why.contains("direction of the copies"), "{what}: {why}");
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
    assert_eq!(notes(&read, "Cut"), [VERSION, DIRECTION], "the file keeps the hold");
    let mut h = History::default();
    h.execute(&read, MarkOperationReviewed::new(&read, "Cut").expect("reviewed"));
    let again = new_world();
    open(&again, &save_text(&read).expect("save")).expect("open");
    assert!(notes(&again, "Cut").is_empty(), "the file keeps the review");
}

/// The same shape again and a part that no member cuts ask nothing. A folder
/// with one copy has no direction to check: only its member asks (#8811).
#[test]
fn a_new_version_that_moves_no_member_asks_nothing() {
    let (world, mut h, _) = patterned(2);
    update(&world, &mut h, "part", target());
    assert!(notes(&world, "Cut").is_empty(), "the same shape");
    let (world, mut h, _) = patterned(1);
    update(&world, &mut h, "part", turned(90.0));
    assert_eq!(notes(&world, "Cut"), [VERSION], "one copy is the member itself");
    let (world, mut h, _) = patterned(2);
    h.execute(&world, ImportModel::from_mesh("other", Mesh::from_facets(target())));
    update(&world, &mut h, "other", turned(90.0));
    assert!(notes(&world, "Cut").is_empty(), "no member cuts the other model");
}

/// A member that cuts a `FromModel` stock copy of the part: the copy is
/// searched with the part, so a version turned by 180 holds the folder.
#[test]
fn a_new_version_holds_a_folder_whose_member_cuts_a_stock_copy() {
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
    update(&world, &mut h, "part", turned(180.0));
    assert_held(&world, &mut h, "a stock copy turned by 180");
}
