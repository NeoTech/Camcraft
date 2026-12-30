//! #10166: a step gives an operation another stock, and a jaw of another setup stands in it.
//! `SetStock` puts a new solid there. A pick of the stock source, a link, and the delete of a
//! setup give the setup the block of another one. An operation with its places on the part
//! cuts the new stock all the same, and no check of its setup reads the jaw.
//! Provenance: the steps of the issue, over the job of `casting_round_a_jaw`.
use super::casting_round_a_jaw::{Step, jaw_at, job, raw_stock_only, turn};
use super::import_into_casting::{JAW, jaw_of_setup2, plain_jaw, source, tag_for};
use super::turn_casting::reviewed;
use super::turn_fixture_casting::{casting, program};
use super::turn_into_casting::carried;
use super::version_places::own_notes;
use super::version_places_stock::{block, stock_from};
use super::*;
use camcraft_app::commands::turn_places::LOOSE;
use camcraft_app::commands::{ActivateSetup, CreateSetup, DeleteEntity, DeleteSetup, SetSetupRelative, SetSetupStockSource};
use camcraft_app::setup_stock::{StockSource, uses_carried_stock};
use camcraft_app::{setup, stock_proposal};

fn activate(world: &World, h: &mut History, name: &str) {
    if setup::active(world).as_deref() != Some(name) {
        h.execute(world, ActivateSetup::new(world, Some(name)).expect("activate"));
    }
}

/// A box stock of the active setup where the casting is, from Z-10 to Z10, `long` in X.
fn boxed(world: &World, h: &mut History, long: f64) {
    let shape = StockShape::Box { dx: long, dy: 60.0, dz: 20.0 };
    let at = Location { pos: Point3::new(0.0, 0.0, -10.0), ..Default::default() };
    h.execute(world, SetStock::new(world, shape, at).expect("a box"));
}

fn delete(world: &World, h: &mut History, name: &str) {
    h.execute(world, DeleteEntity::new(world, name).expect("delete"));
}

/// The step asks or not, its undo takes the note away, and its redo writes it again.
fn wrong_note(world: &World, h: &mut History, step: impl FnOnce(&World, &mut History), asks: bool) -> Option<String> {
    reviewed(world, h);
    step(world, h);
    let by: &[&str] = if asks { &[LOOSE] } else { &[] };
    let said = own_notes(world, "Slot");
    let undone = h.undo(world) && own_notes(world, "Slot").is_empty();
    let redone = h.redo(world) && own_notes(world, "Slot") == by;
    (said != by || !undone || !redone).then(|| format!("{said:?}, undo={undone}, redo={redone}"))
}

/// The two castings that a new stock can be made from.
fn models(world: &World, h: &mut History) {
    for (name, long) in [("long", 180.0), ("short", 110.0)] {
        h.execute(world, ImportModel::from_mesh(name, Mesh::from_facets(block(long, 60.0, 20.0))));
    }
}

/// A casting that is no stock is a part that the tool would cut, so only the used one stays.
fn without(world: &World, h: &mut History, other: &str) {
    delete(world, h, "blank");
    delete(world, h, other);
    raw_stock_only(world, h);
}

/// The jaw at X-80 is from X-84 to X-76, and its top is at Z7. The tool goes to Z6. The old
/// stock ends at X-50. After the step only the note can hold the post, so a silent row posts
/// the program of the same steps in the job with no jaw.
fn asks_at_a_new_stock_round_a_jaw(kind: OpType) {
    let one_box: Step = |w, h| {
        boxed(w, h, 100.0);
        delete(w, h, "blank");
    };
    let nothing: Step = |_, _| ();
    let rows: [(&str, Step, Step, Step, bool); 6] = [
        ("a longer model", models, |w, h| stock_from(w, h, "long"), |w, h| without(w, h, "short"), true),
        ("a model beside the jaw", models, |w, h| stock_from(w, h, "short"), |w, h| without(w, h, "long"), false),
        ("a longer box", one_box, |w, h| boxed(w, h, 180.0), nothing, true),
        ("a box beside the jaw", one_box, |w, h| boxed(w, h, 110.0), nothing, false),
        ("a box against the jaw", one_box, |w, h| boxed(w, h, 152.0), nothing, false),
        ("the same box again", one_box, |w, h| boxed(w, h, 100.0), nothing, false),
    ];
    let mut bad = Vec::new();
    for (what, first, step, after, asks) in rows {
        let (world, mut h) = job(kind);
        first(&world, &mut h);
        step(&world, &mut h);
        after(&world, &mut h);
        let clear = program(&world, &mut h).unwrap_or_else(|why| panic!("{kind:?}, {what}: posts with no jaw: {why}"));
        let (world, mut h) = job(kind);
        first(&world, &mut h);
        jaw_of_setup2(&world, &mut h, -80.0);
        if let Some(why) = wrong_note(&world, &mut h, step, asks) {
            bad.push(format!("{kind:?}, {what}: {why}"));
        }
        after(&world, &mut h);
        let end = program(&world, &mut h);
        let held = end.as_ref().is_err_and(|why| why.contains("Slot") && why.contains(LOOSE));
        let right = if asks { held } else { end.as_deref() == Ok(clear.as_str()) };
        reviewed(&world, &mut h);
        let last = program(&world, &mut h);
        if !right || last.as_deref() != Ok(clear.as_str()) {
            bad.push(format!("{kind:?}, {what}: the post {:?}, after the review {:?}", end.map(|p| p.len()), last.map(|p| p.len())));
        }
    }
    assert!(bad.is_empty(), "{} rows:\n{}", bad.len(), bad.join("\n"));
}

#[test]
fn a_slot_on_the_part_asks_at_a_new_stock_round_a_jaw() {
    asks_at_a_new_stock_round_a_jaw(OpType::Slot);
}

#[test]
fn a_face_on_the_part_asks_at_a_new_stock_round_a_jaw() {
    asks_at_a_new_stock_round_a_jaw(OpType::Face);
}

#[test]
fn a_pocket_on_the_part_asks_at_a_new_stock_round_a_jaw() {
    asks_at_a_new_stock_round_a_jaw(OpType::Pocket);
}

#[test]
fn a_contour_on_the_part_asks_at_a_new_stock_round_a_jaw() {
    asks_at_a_new_stock_round_a_jaw(OpType::Contour);
}

/// The strike check of Setup1 reads its own jaw. A stock that is made from the jaw is the jaw
/// that is cut. The same stock again after the review changes nothing. An operation on the
/// stock asks as one on the part.
#[test]
fn a_new_stock_asks_only_for_a_jaw_that_no_check_reads() {
    let own: Step = |w, h| {
        plain_jaw(w, h, -80.0);
        tag_for(w, h, "Setup1");
    };
    let other: Step = |w, h| jaw_of_setup2(w, h, -80.0);
    let in_long: Step = |w, h| {
        jaw_of_setup2(w, h, -80.0);
        boxed(w, h, 180.0);
    };
    let long: Step = |w, h| boxed(w, h, 180.0);
    let rows: [(&str, bool, Step, Step, bool); 5] = [
        ("a jaw of the own setup", true, own, long, false),
        ("the stock is made from the jaw", true, other, |w, h| stock_from(w, h, JAW), false),
        ("the same stock again", true, in_long, long, false),
        ("another stock with the jaw in it before and after", true, in_long, |w, h| boxed(w, h, 190.0), true),
        ("an operation on the stock", false, other, long, true),
    ];
    let mut bad = Vec::new();
    for (what, on_part, before, step, asks) in rows {
        let (world, mut h) = if on_part { job(OpType::Slot) } else { casting() };
        before(&world, &mut h);
        if let Some(why) = wrong_note(&world, &mut h, step, asks) {
            bad.push(format!("{what}: {why}"));
        }
    }
    assert!(bad.is_empty(), "{} rows:\n{}", bad.len(), bad.join("\n"));
}

/// Setup2 takes the stock of Setup1, and the jaw is of Setup3. Setup2 can hold that stock
/// turned, and the jaw stands still: X-80 of the stock is Y-80 there. Setup1 can have no
/// stock before the step.
#[test]
fn a_new_stock_is_read_as_the_setup_that_takes_it_holds_it() {
    let rows = [(0.0, -80.0, 0.0, true), (0.0, 0.0, -80.0, false), (90.0, 0.0, -80.0, true), (90.0, -80.0, 0.0, false)];
    let mut bad = Vec::new();
    for ((angle, x, y, asks), none_yet) in rows.into_iter().flat_map(|r| [(r, false), (r, true)]) {
        let (world, mut h, _) = carried(0.0, 6.0);
        if angle != 0.0 {
            turn(&world, &mut h, "Setup2", angle);
        }
        source(&world, "next part");
        jaw_at(&world, &mut h, x, y, "Setup3");
        activate(&world, &mut h, "Setup1");
        if none_yet {
            delete(&world, &mut h, &setup::stock_entity_name(&world, Some("Setup1")));
        }
        if let Some(why) = wrong_note(&world, &mut h, |w, h| boxed(w, h, 180.0), asks) {
            bad.push(format!("Setup2 at {angle}, the jaw at X{x} Y{y}, none before={none_yet}: {why}"));
        }
    }
    assert!(bad.is_empty(), "{} rows:\n{}", bad.len(), bad.join("\n"));
}

fn pick(world: &World, h: &mut History, setup: &str, from: StockSource) {
    h.execute(world, SetSetupStockSource::new(world, setup, from).expect("the pick"));
}

fn link(world: &World, h: &mut History) {
    h.execute(world, SetSetupRelative::link(world, "Setup2", "Setup1", [0.0; 3]).expect("link"));
}

/// One row: the setup of the Slot, what comes before, the step, the length of the box of
/// Setup2, whether the setup of the Slot takes the casting of Setup1 after the step, the X of
/// the jaw, and whether the step asks.
struct Row(&'static str, &'static str, Step, Step, f64, bool, f64, bool);

/// The casting of Setup1 ends at X-50. Setup2 has a box of its own, and it takes the casting or
/// leaves it. Or the Slot is in Setup3, which takes the box of Setup2, and then the casting
/// when Setup2 goes away. The jaw is of a setup that stays, and not of the one with the Slot.
#[test]
fn a_step_that_gives_a_setup_the_block_of_another_one_asks() {
    let nothing: Step = |_, _| ();
    let takes: Step = |w, h| pick(w, h, "Setup2", StockSource::FromPrevious);
    let owns: Step = |w, h| pick(w, h, "Setup2", StockSource::Own);
    let third: Step = |w, h| pick(w, h, "Setup3", StockSource::FromPrevious);
    let unlinks: Step = |w, h| h.execute(w, SetSetupRelative::unlink(w, "Setup2").expect("unlink"));
    let deletes: Step = |w, h| h.execute(w, DeleteSetup::new(w, "Setup2").expect("an empty setup"));
    let rows = [
        Row("the pick of the block before", "Setup2", nothing, takes, 40.0, true, -35.0, true),
        Row("the pick of the block before, beside", "Setup2", nothing, takes, 40.0, true, -80.0, false),
        Row("the pick of the own block", "Setup2", takes, owns, 180.0, false, -80.0, true),
        Row("the pick of the own block, beside", "Setup2", takes, owns, 40.0, false, -35.0, false),
        Row("a link", "Setup2", nothing, link, 40.0, true, -35.0, true),
        Row("a link, beside", "Setup2", nothing, link, 40.0, true, -80.0, false),
        Row("an unlink", "Setup2", link, unlinks, 180.0, false, -80.0, true),
        Row("an unlink, beside", "Setup2", link, unlinks, 40.0, false, -35.0, false),
        Row("the delete of the setup between", "Setup3", third, deletes, 40.0, true, -35.0, true),
        Row("the delete of the setup between, beside", "Setup3", third, deletes, 40.0, true, -80.0, false),
    ];
    let mut bad = Vec::new();
    for Row(what, last, before, step, own, takes_one, x, asks) in rows {
        let (world, mut h) = casting();
        h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup3"));
        activate(&world, &mut h, "Setup2");
        boxed(&world, &mut h, own);
        let e = model::find_by_name(&world, "Slot").expect("the slot");
        let mut op = model::operation_of(&world, &e).expect("params");
        op.setup = Some(last.to_owned());
        e.entity_view(&world).set(op);
        source(&world, "next part");
        before(&world, &mut h);
        jaw_at(&world, &mut h, x, 0.0, if last == "Setup3" { "Setup1" } else { "Setup3" });
        if let Some(why) = wrong_note(&world, &mut h, step, asks) {
            bad.push(format!("{what}: {why}"));
        }
        assert_eq!(uses_carried_stock(&world, Some(last)), takes_one, "{what}");
    }
    assert!(bad.is_empty(), "{} rows:\n{}", bad.len(), bad.join("\n"));
}

/// The window lays a proposed stock outside the history, so it writes no note. The step that
/// states the same block asks, and the same step again does not.
#[test]
fn a_proposed_stock_asks_when_it_is_stated() {
    let (world, mut h) = casting();
    let e = model::find_by_name(&world, "Slot").expect("the slot");
    let slot = model::operation_of(&world, &e).expect("params");
    delete(&world, &mut h, "Slot");
    let stock = setup::stock_entity_name(&world, Some("Setup1"));
    delete(&world, &mut h, &stock);
    h.execute(&world, stock_proposal::propose(&world, 2.0).expect("a proposal"));
    assert!(stock_proposal::of_setup(&world, Some("Setup1")));
    h.execute(&world, CreateOperation::new(&world, "Slot", &slot.tool, SrcRef::Entity("part".into()), slot.params).expect("the slot"));
    jaw_of_setup2(&world, &mut h, -30.0);
    let laid = model::find_by_name(&world, &stock).expect("the proposal");
    let (shape, at) = (model::stock_def_of(&world, &laid).expect("a box"), model::transform_of(&world, &laid).expect("its place"));
    let state = |w: &World, h: &mut History| h.execute(w, SetStock::new(w, shape.clone(), at).expect("the same block"));
    assert_eq!(wrong_note(&world, &mut h, state, true), None, "the proposal is stated");
    assert_eq!(wrong_note(&world, &mut h, state, false), None, "stated again");
}
