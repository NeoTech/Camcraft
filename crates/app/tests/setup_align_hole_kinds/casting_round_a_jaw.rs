//! #10144: the casting comes round a jaw of another setup that stands still. #10111 reads the
//! jaw when the jaw changes. Here the casting moves, gets a larger version, or turns with its
//! setup, and an operation with its places on the part cuts it all the same.
//! Provenance: the steps of the issue, over the job of `turn_fixture_casting`.
use super::import_into_casting::{JAW, jaw_of_setup2, plain_jaw, source, tag_for, typed_heights};
use super::into_casting_round_part::in_the_part;
use super::turn_casting::{floor, reviewed};
use super::turn_fixture_casting::{casting, program};
use super::turn_into_casting::carried;
use super::version_into_casting::at;
use super::version_places::{own_notes, update};
use super::version_places_stock::block;
use super::*;
use camcraft_app::commands::turn_places::{LOOSE, VERSION};
use camcraft_app::commands::{ImportFixture, MoveModel, SetStockSourceOnly};

pub(super) type Step = fn(&World, &mut History);

fn casting_to(world: &World, h: &mut History, x: f64) {
    let to = Location { pos: Point3::new(x, 0.0, 0.0), ..Default::default() };
    h.execute(world, MoveModel::new(world, "blank", to).expect("move the casting"));
}

fn casting_of(world: &World, h: &mut History, long: f64) {
    update(world, h, "blank", block(long, 60.0, 20.0));
}

pub(super) fn raw_stock_only(world: &World, h: &mut History) {
    h.execute(world, SetStockSourceOnly::new(world, true).expect("raw stock only"));
}

/// The step ends the mark "raw stock only", and the gouge check holds the post then. The user
/// sets the mark again, and only the review note can hold the program. With no note the post
/// gives the `clear` program: the one after the same step in the job with no jaw.
fn wrong(world: &World, h: &mut History, step: Step, by: &[&str], clear: &str) -> Option<String> {
    reviewed(world, h);
    let first = program(world, h);
    step(world, h);
    let said = own_notes(world, "Slot");
    raw_stock_only(world, h);
    let end = program(world, h);
    let held = end.as_ref().is_err_and(|why| why.contains("Slot") && by.iter().any(|note| why.contains(note)));
    let right = said == by && if by.is_empty() { end.as_deref() == Ok(clear) } else { held };
    // The path, the mark, then the step.
    let undone = h.undo(world) && h.undo(world) && h.undo(world) && own_notes(world, "Slot").is_empty() && program(world, h) == first;
    step(world, h);
    let redone = h.undo(world) && h.redo(world) && own_notes(world, "Slot") == by;
    reviewed(world, h);
    raw_stock_only(world, h);
    let after = program(world, h);
    let posts = after.as_deref() == Ok(clear);
    (!right || !undone || !redone || !posts).then(|| format!("{said:?}, {}, undo={undone}, redo={redone}, after the review: {:?}", end.err().unwrap_or_else(|| "it posts".into()), after.err()))
}

/// The operation on the part, in the casting.
pub(super) fn job(kind: OpType) -> (World, History) {
    let (world, h) = casting();
    typed_heights(&world, kind);
    source(&world, "part");
    if kind == OpType::Contour {
        in_the_part(&world);
    }
    (world, h)
}

/// The side of the casting is at X-50, and the top of the jaw at Z7. The tool goes to Z6.
/// The jaw at X-80 is from X-84 to X-76.
fn asks_when_the_casting_comes_round_a_jaw(kind: OpType) {
    let away: Step = |w, h| jaw_of_setup2(w, h, -80.0);
    let inside: Step = |w, h| jaw_of_setup2(w, h, -30.0);
    let rows: [(&str, Step, Step, &[&str]); 6] = [
        ("moves onto the jaw", away, |w, h| casting_to(w, h, -40.0), &[LOOSE]),
        ("grows onto the jaw", away, |w, h| casting_of(w, h, 180.0), &[VERSION]),
        ("moves, with the jaw in it before and after", inside, |w, h| casting_to(w, h, -5.0), &[LOOSE]),
        ("moves beside the jaw", away, |w, h| casting_to(w, h, -10.0), &[]),
        ("moves against the jaw", away, |w, h| casting_to(w, h, -26.0), &[]),
        ("grows beside the jaw", away, |w, h| casting_of(w, h, 110.0), &[]),
    ];
    let mut bad = Vec::new();
    for (what, before, step, by) in rows {
        let (world, mut h) = job(kind);
        step(&world, &mut h);
        raw_stock_only(&world, &mut h);
        let clear = program(&world, &mut h).unwrap_or_else(|why| panic!("{kind:?}, {what}: posts with no jaw: {why}"));
        let (world, mut h) = job(kind);
        before(&world, &mut h);
        reviewed(&world, &mut h);
        program(&world, &mut h).unwrap_or_else(|why| panic!("{kind:?}, {what}: posts before: {why}"));
        if let Some(why) = wrong(&world, &mut h, step, by, &clear) {
            bad.push(format!("{kind:?}, {what}: {why}"));
        }
    }
    assert!(bad.is_empty(), "{} rows:\n{}", bad.len(), bad.join("\n"));
}

#[test]
fn a_slot_on_the_part_asks_when_the_casting_comes_round_a_jaw() {
    asks_when_the_casting_comes_round_a_jaw(OpType::Slot);
}

#[test]
fn a_face_on_the_part_asks_when_the_casting_comes_round_a_jaw() {
    asks_when_the_casting_comes_round_a_jaw(OpType::Face);
}

#[test]
fn a_pocket_on_the_part_asks_when_the_casting_comes_round_a_jaw() {
    asks_when_the_casting_comes_round_a_jaw(OpType::Pocket);
}

#[test]
fn a_contour_on_the_part_asks_when_the_casting_comes_round_a_jaw() {
    asks_when_the_casting_comes_round_a_jaw(OpType::Contour);
}

/// The strike check of Setup1 reads a jaw of Setup1, so that one needs no note.
#[test]
fn a_jaw_of_the_own_setup_asks_nothing_when_the_casting_comes_round_it() {
    let steps: [(&str, Step); 2] = [("move", |w, h| casting_to(w, h, -40.0)), ("version", |w, h| casting_of(w, h, 180.0))];
    for (what, step) in steps {
        let (world, mut h) = job(OpType::Slot);
        plain_jaw(&world, &mut h, -80.0);
        tag_for(&world, &mut h, "Setup1");
        reviewed(&world, &mut h);
        program(&world, &mut h).unwrap_or_else(|why| panic!("{what}: posts before: {why}"));
        step(&world, &mut h);
        assert!(own_notes(&world, "Slot").is_empty(), "{what}: {:?}", own_notes(&world, "Slot"));
    }
}

pub(super) fn jaw_at(world: &World, h: &mut History, x: f64, y: f64, setup: &str) {
    let import = ImportModel::from_mesh(JAW, Mesh::from_facets(at(x, y, block(8.0, 8.0, 14.0))));
    h.execute(world, ImportFixture::new(world, import, Some(setup)).expect("the jaw"));
}

/// The turn about the origin, as the setup holds the part.
fn turned_by(angle: f64) -> Option<Location> {
    let half = (angle / 2.0).to_radians();
    (angle != 0.0).then(|| Location { pos: Point3::new(0.0, 0.0, 0.0), rot: [0.0, 0.0, half.sin(), half.cos()] })
}

pub(super) fn turn(world: &World, h: &mut History, setup: &str, angle: f64) {
    h.execute(world, AlignPartToSetup::new(world, setup, turned_by(angle)).expect("turn the setup"));
}

/// The casting is 100 mm in X and 60 mm in Y. The jaw at Y-42 is beside it, and a quarter turn
/// of the setup puts the casting on it. Setup1 has the casting, or Setup2 takes it from Setup1.
#[test]
fn a_turn_of_the_setup_that_puts_the_casting_on_a_jaw_asks() {
    let rows = [("onto the jaw", -42.0, 90.0, true), ("a half turn beside it", -42.0, 180.0, false), ("a quarter turn beside it", -70.0, 90.0, false)];
    let mut bad = Vec::new();
    for ((what, y, angle, asks), carries) in rows.into_iter().flat_map(|r| [(r, false), (r, true)]) {
        let (world, mut h) = if carries {
            let (world, h, _) = carried(0.0, 6.0);
            (world, h)
        } else {
            let (world, h) = casting();
            floor(&world, 6.0);
            (world, h)
        };
        // Not "part": it is a jaw itself in the carried job.
        source(&world, "next part");
        jaw_at(&world, &mut h, 0.0, y, if carries { "Setup3" } else { "Setup2" });
        reviewed(&world, &mut h);
        turn(&world, &mut h, if carries { "Setup2" } else { "Setup1" }, angle);
        let said = own_notes(&world, "Slot");
        let by: &[&str] = if asks { &[LOOSE] } else { &[] };
        let back = h.undo(&world) && own_notes(&world, "Slot").is_empty() && h.redo(&world) && own_notes(&world, "Slot") == by;
        if said != by || !back {
            bad.push(format!("{what}, carried={carries}: {said:?}, undo and redo={back}"));
        }
    }
    assert!(bad.is_empty(), "{} rows:\n{}", bad.len(), bad.join("\n"));
}

/// Setup2 holds the casting of Setup1 turned, and a jaw of Setup3 stands still in Setup2. The
/// casting moves in the document, and Setup2 sees that move turned: X-40 there is Y-40 here.
#[test]
fn a_carried_casting_is_read_as_the_setup_of_the_operation_holds_it() {
    let mut bad = Vec::new();
    for (what, x, y, asks) in [("on the turned casting", 0.0, -80.0, true), ("where the document has the casting", -80.0, 0.0, false)] {
        let (world, mut h, _) = carried(0.0, 6.0);
        turn(&world, &mut h, "Setup2", 90.0);
        source(&world, "next part");
        jaw_at(&world, &mut h, x, y, "Setup3");
        reviewed(&world, &mut h);
        for (step, note) in [(casting_to as fn(&World, &mut History, f64), LOOSE), (casting_of, VERSION)] {
            step(&world, &mut h, if note == LOOSE { -40.0 } else { 180.0 });
            let said = own_notes(&world, "Slot");
            if said != if asks { vec![note.to_owned()] } else { Vec::new() } {
                bad.push(format!("{what}, {note}: {said:?}"));
            }
            assert!(h.undo(&world) && own_notes(&world, "Slot").is_empty(), "{what}: undo");
        }
    }
    assert!(bad.is_empty(), "{} rows:\n{}", bad.len(), bad.join("\n"));
}
