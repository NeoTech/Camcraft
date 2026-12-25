//! #8790: the walk to the carried stock steps over an old copy in Setup2, which
//! is made from the part. The stock of Setup1 is made from a casting now. The
//! program cuts the casting, and nothing shows which of the two bodies the places
//! belong to: the move of each one asks.
//! Provenance: the rows of review 6507109201 of #8790, over the analytic plate of
//! the parent suite.
use super::*;
use camcraft_app::commands::{EditOperationParams, SetStockSourceOnly};

/// Setup1 with a stock made from `first`, Setup2 with a copy that nobody edited of
/// its stock before, made from the part, and `Cut` in Setup3, which takes what is
/// left. `active` puts an operation in Setup1 or Setup2.
fn old_copy(first: &str, casting: Mesh, (p, tool): (OpParams, &'static str), active: &[(&str, &str)]) -> (World, History) {
    let (world, mut h) = document(Case::Baked, tool);
    h.execute(&world, ImportModel::from_mesh("other", casting));
    h.execute(&world, SetStock::new(&world, made_from("part"), Location::default()).expect("the stock of Setup1"));
    h.execute(&world, CreateSetup::new(&world, None, Some("Setup1")).expect("Setup2 with a copy"));
    assert!(!camcraft_app::setup_stock::has_declared_stock(&world, Some("Setup2")), "a copy that nobody edited");
    activate(&world, &mut h, "Setup1");
    if first != "part" {
        h.execute(&world, SetStock::new(&world, made_from(first), Location::default()).expect("a new stock of Setup1"));
        h.execute(&world, SetStockSourceOnly::new(&world, true).expect("raw stock only"));
    }
    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup3"));
    h.execute(&world, SetSetupStockSource::new(&world, "Setup3", StockSource::FromPrevious).expect("what is left"));
    for (name, at) in active.iter().copied().chain([("Cut", "Setup3")]) {
        activate(&world, &mut h, at);
        h.execute(&world, CreateOperation::new(&world, name, tool, SrcRef::Stock, p.clone()).expect("create"));
    }
    (world, h)
}

/// A block around the plate.
fn casting() -> Mesh {
    camcraft_app::geometry::cube(Point3::new(-50.0, -30.0, -HALF_T), Point3::new(50.0, 30.0, HALF_T))
}

fn suppress(world: &World, h: &mut History, name: &str, on: bool) {
    h.execute(world, EditOperationParams::with_suppressed(world, name, on).expect("suppress"));
}

/// The rows of the review. From 0.5 mm on the gouge check stops the old hole, and
/// under it only the question does.
#[test]
fn a_drill_over_an_old_copy_of_the_part_is_held_after_each_move_of_the_part() {
    let first = [("First", "Setup1")];
    let program = |world: &World, h: &mut History| {
        h.execute(world, GenerateOperation::new(world, "First").expect("its path"));
        posts(world, h)
    };
    let (world, mut h) = old_copy("other", casting(), one_hole(), &first);
    program(&world, &mut h).expect("the hole of the part, before the move");
    for x in [0.05, 0.2, 0.3, 2.0] {
        let (world, mut h) = old_copy("other", casting(), one_hole(), &first);
        let before = drill_holes(&world);
        h.execute(&world, MoveModel::new(&world, "part", shift(x, 0.0)).expect("move the part"));
        assert_eq!(notes(&world, "Cut"), [LOOSE], "X{x}");
        assert!(drill_holes(&world) == before, "X{x}: nothing shows where the hole goes");
        let why = program(&world, &mut h).expect_err("held");
        assert!(x > 0.4 || why.contains(LOOSE), "X{x}: {why}");
        assert!(h.undo(&world) && h.undo(&world) && h.undo(&world), "X{x}");
        assert!(notes(&world, "Cut").is_empty(), "X{x}: undo");
    }
}

/// One review is the answer, and the next move asks again.
#[test]
fn one_review_answers_the_move_over_an_old_copy() {
    let (world, mut h) = old_copy("other", casting(), a_slot(), &[]);
    for x in [0.2, 0.4] {
        h.execute(&world, MoveModel::new(&world, "part", shift(x, 0.0)).expect("move the part"));
        assert_eq!(notes(&world, "Cut"), [LOOSE], "X{x}");
        h.execute(&world, MarkOperationReviewed::new(&world, "Cut").expect("checked"));
        assert!(notes(&world, "Cut").is_empty(), "X{x}");
    }
}

/// A suppression moves the origin from one of the two blocks to the other. The
/// question does not depend on which operations are active at the move.
#[test]
fn the_move_of_each_body_asks_whichever_operations_are_active() {
    /// The name of the row, the operations before `Cut` with their setups, and the
    /// ones that are suppressed at the move.
    type Row = (&'static str, &'static [(&'static str, &'static str)], &'static [&'static str]);
    let rows: [Row; 5] = [
        ("Cut only", &[], &[]),
        ("Cut suppressed", &[], &["Cut"]),
        ("Cut suppressed, one in Setup1", &[("First", "Setup1")], &["Cut"]),
        ("one in Setup2", &[("Mid", "Setup2")], &[]),
        ("one in Setup2, suppressed", &[("Mid", "Setup2")], &["Mid"]),
    ];
    let mut origins = Vec::new();
    for (row, active, off) in rows {
        for body in ["other", "part"] {
            let (world, mut h) = old_copy("other", inside(), a_slot(), active);
            off.iter().for_each(|name| suppress(&world, &mut h, name, true));
            origins.push(camcraft_app::setup_stock::effective_stock_setup(&world, Some("Setup3")));
            h.execute(&world, MoveModel::new(&world, body, shift(4.0, 1.0)).expect("move"));
            off.iter().for_each(|name| suppress(&world, &mut h, name, false));
            assert_eq!(notes(&world, "Cut"), [LOOSE], "{row}: {body} moves");
        }
    }
    for at in ["Setup1", "Setup2"] {
        assert!(origins.contains(&Some(at.to_owned())), "the rows have the two origins: {origins:?}");
    }
}

/// The old copy is a box around the two bodies, so it names none of them. The
/// casting of Setup1 is what is cut, and the box can be of the part.
#[test]
fn an_old_box_that_names_no_part_asks_for_each_body() {
    for body in ["other", "part"] {
        let (p, tool) = a_slot();
        let (world, mut h) = document(Case::Baked, tool);
        h.execute(&world, ImportModel::from_mesh("other", inside()));
        h.execute(&world, CreateSetup::new(&world, None, Some("Setup1")).expect("Setup2 with a copy of the box"));
        activate(&world, &mut h, "Setup1");
        h.execute(&world, SetStock::new(&world, made_from("other"), Location::default()).expect("a new stock of Setup1"));
        h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup3"));
        h.execute(&world, SetSetupStockSource::new(&world, "Setup3", StockSource::FromPrevious).expect("what is left"));
        activate(&world, &mut h, "Setup3");
        h.execute(&world, CreateOperation::new(&world, "Cut", tool, SrcRef::Stock, p).expect("create"));
        h.execute(&world, MoveModel::new(&world, body, shift(4.0, 1.0)).expect("move"));
        assert_eq!(notes(&world, "Cut"), [LOOSE], "{body} moves");
    }
}

/// The part has a tag, so a fixture command moves it.
#[test]
fn the_part_of_an_old_copy_that_turns_as_a_fixture_asks() {
    let (world, mut h) = old_copy("other", inside(), a_slot(), &[]);
    let before = cut(&world);
    turn_part(&world, &mut h);
    assert_eq!(notes(&world, "Cut"), [LOOSE]);
    assert!(cut(&world).params == before.params, "a fixture takes no slot along");
}

/// The part of the old copy moved between the copy and the paste.
#[test]
fn a_paste_over_an_old_copy_asks_after_a_move_of_its_part() {
    for moved in [false, true] {
        let (world, mut h) = old_copy("other", inside(), a_slot(), &[]);
        let op = cut(&world);
        let places = Places::copy(&world, &op);
        if moved {
            h.execute(&world, MoveModel::new(&world, "part", shift(4.0, 1.0)).expect("move the part"));
        }
        let (pasted, said) = paste(&world, &places, &op, "Setup3");
        went(&op, &pasted, [0.0, 0.0], &format!("moved={moved}"));
        assert_eq!(said, vec![LOOSE; usize::from(moved)], "moved={moved}");
    }
}

/// The two blocks are made from the same part: it takes the places along, and
/// nothing asks. A block that the user set in Setup2 ends the walk, so the casting
/// of Setup1 is not a stock of `Cut`.
#[test]
fn blocks_that_name_one_part_ask_nothing() {
    for declared in [false, true] {
        let (world, mut h) = old_copy(if declared { "other" } else { "part" }, inside(), a_slot(), &[]);
        if declared {
            activate(&world, &mut h, "Setup2");
            h.execute(&world, SetStock::new(&world, made_from("part"), Location::default()).expect("a block that the user set"));
            activate(&world, &mut h, "Setup3");
        }
        let before = cut(&world);
        h.execute(&world, MoveModel::new(&world, "other", shift(4.0, 1.0)).expect("move the other body"));
        assert!(cut(&world) == before, "declared={declared}: the other body");
        h.execute(&world, MoveModel::new(&world, "part", shift(4.0, 1.0)).expect("move the part"));
        went(&before, &cut(&world), [4.0, 1.0], &format!("declared={declared}"));
        assert!(notes(&world, "Cut").is_empty(), "declared={declared}: {:?}", notes(&world, "Cut"));
    }
}
