//! #10170: how long a yes holds. It covers exactly the fixtures that the question named, each with its shape
//! and its place, while the setup stands where it did. A cut, a tool, the order, the stock and the machine
//! decide only which fixtures are named.
//! Provenance: the five rules of the lead on pull request #10402, over the job of `one_question`.
use super::at_the_post::{slot_at, waiting};
use super::casting_round_a_jaw::{casting_of, turn};
use super::import_into_casting::{JAW, jaw, jaw_of_setup2};
use super::one_question::{job, settled, yes};
use super::turn_casting::floor;
use super::turn_fixture_casting::program;
use super::version_into_casting::{at, move_to, reopened};
use super::version_places::update;
use super::version_places_stock::block;
use super::*;
use camcraft_app::commands::{DeleteEntity, ImportFixture, LoadMachine, SetSetupWorkOffset, SetWcsFlip, SetWcsOrigin, TagFixture};
use camcraft_app::fixture_elsewhere::questions;

type Change = fn(&World, &mut History);

/// Another body of Setup2: the jaw with its middle at this X.
fn more(world: &World, h: &mut History, x: f64) {
    let import = ImportModel::from_mesh("More", Mesh::from_facets(jaw(x)));
    h.execute(world, ImportFixture::new(world, import, Some("Setup2")).expect("a jaw"));
}

/// The fields of the one slot.
fn with_params(world: &World, change: impl FnOnce(&mut OpParams)) {
    let e = model::find_by_name(world, "Slot").expect("the slot");
    let mut op = model::operation_of(world, &e).expect("params");
    change(&mut op.params);
    e.entity_view(world).set(op);
}

fn to_zero(world: &World, h: &mut History, pos: Point3) {
    let to = Location { pos, ..Default::default() };
    h.execute(world, SetWcsOrigin::for_setup(world, Some("Setup1"), to).expect("the zero of Setup1"));
}

/// A yes about the jaw in the slot of Setup1, and then this change. What does the post ask?
fn after_a_yes(before: Change, change: Change) -> (Vec<Vec<String>>, Result<String, String>) {
    let (world, mut h) = job();
    jaw_of_setup2(&world, &mut h, -30.0);
    before(&world, &mut h);
    settled(&world, &mut h);
    program(&world, &mut h).expect_err("the question");
    yes(&world, &mut h, "Setup1");
    program(&world, &mut h).expect("posts after the yes");
    change(&world, &mut h);
    settled(&world, &mut h);
    let end = program(&world, &mut h);
    (waiting(&world), end)
}

/// The change, and the names in the question after it. No name: it posts.
fn each(rows: &[(&str, Change, &[&str])]) {
    let mut bad = Vec::new();
    for (what, change, names) in rows {
        let (asked, end) = after_a_yes(|_, _| {}, *change);
        let right = if names.is_empty() { asked.is_empty() && end.is_ok() } else { asked == [names.to_vec()] && end.is_err() };
        if !right {
            bad.push(format!("{what}: asks about {asked:?}, {:?}", end.map(|p| p.len())));
        }
    }
    assert!(bad.is_empty(), "{} of {} rows:\n{}", bad.len(), rows.len(), bad.join("\n"));
}

#[test]
fn a_yes_holds_over_a_change_of_the_cuts() {
    each(&[
        ("a deeper cut", |w, _| floor(w, 5.5), &[]),
        ("a cut 1 mm beside the old one", |w, _| slot_at(w, -29.0, 0.0), &[]),
        ("another feed", |w, _| with_params(w, |p| if let OpParams::Slot { feed, .. } = p { *feed *= 0.5 }), &[]),
        ("another clearance height", |w, _| with_params(w, |p| if let OpParams::Slot { clearance_z, .. } = p { *clearance_z = Height::fixed(45.0) }), &[]),
        ("another tool", |w, h| {
            let tool = catalog().into_iter().find(|(n, _)| *n == "EM-1000-4FL").map(|(_, t)| t).expect("the tool");
            h.execute(w, AddTool::new(w, "EM-1000-4FL", tool).expect("add the tool"));
            let e = model::find_by_name(w, "Slot").expect("the slot");
            let mut op = model::operation_of(w, &e).expect("params");
            op.tool = "EM-1000-4FL".into();
            if let OpParams::Slot { width, .. } = &mut op.params {
                *width = 12.0;
            }
            e.entity_view(w).set(op);
        }, &[]),
        ("another cut before it", |w, h| {
            let first = model::operation_of(w, &model::find_by_name(w, "Slot").expect("the slot")).expect("params");
            h.execute(w, CreateOperation::new(w, "Early", &first.tool, SrcRef::Stock, first.params).expect("a slot"));
            h.execute(w, camcraft_app::commands::ReorderOperation::new(w, "Early", "Slot", false).expect("the order"));
            h.execute(w, GenerateOperation::new(w, "Early").expect("its path"));
        }, &[]),
        ("another stock", |w, h| casting_of(w, h, 104.0), &[]),
        ("another machine", |w, h| h.execute(w, LoadMachine::builtin(w, "VMC 3-axis").expect("the machine")), &[]),
        ("the turn of the other setup", |w, h| turn(w, h, "Setup2", 90.0), &[]),
        ("a jaw far from the work", |w, h| more(w, h, 200.0), &[]),
    ]);
}

#[test]
fn a_fixture_that_the_question_did_not_name_asks_and_is_named() {
    each(&[
        ("a second jaw in the slot", |w, h| more(w, h, -26.0), &[JAW, "More"]),
        ("a jaw in the stock that no cut meets", |w, h| more(w, h, 20.0), &[JAW, "More"]),
        ("a jaw of the same shape at the same place", |w, h| more(w, h, -30.0), &[JAW, "More"]),
        ("another jaw in the place of the first one", |w, h| {
            h.execute(w, DeleteEntity::new(w, JAW).expect("no jaw"));
            more(w, h, -30.0);
        }, &["More"]),
        ("another shape of the jaw", |w, h| update(w, h, JAW, at(-30.0, 0.0, block(9.0, 8.0, 14.0))), &[JAW]),
        ("the jaw 0.1 mm beside its place", |w, h| move_to(w, h, JAW, 0.1, 0.0), &[JAW]),
    ]);
}

/// The jaw at X200 is no part of the question. The cut goes there, or the stock does.
#[test]
fn a_cut_or_a_stock_that_reaches_another_fixture_asks_and_names_it() {
    let rows: [(&str, Change); 2] = [("a cut", |w, _| slot_at(w, 180.0, 0.0)), ("a stock", |w, h| casting_of(w, h, 420.0))];
    for (what, change) in rows {
        let (asked, end) = after_a_yes(|w, h| more(w, h, 200.0), change);
        assert!(asked == [[JAW, "More"]] && end.is_err(), "{what}: {asked:?}");
    }
}

/// "While Setup1 runs" is another thing when Setup1 stands at another place on the machine.
#[test]
fn a_setup_that_stands_at_another_place_asks_again() {
    each(&[
        ("its turn", |w, h| turn(w, h, "Setup1", 5.0), &[JAW]),
        ("its zero", |w, h| to_zero(w, h, Point3::new(0.1, 0.0, 0.0)), &[JAW]),
        ("its work offset", |w, h| h.execute(w, SetSetupWorkOffset::new(w, "Setup1", Some(1)).expect("the offset")), &[JAW]),
        ("a mirrored axis", |w, h| h.execute(w, SetWcsFlip::for_setup(w, Some("Setup1"), [true, false, false]).expect("the mirror")), &[JAW]),
    ]);
}

/// A fixture that went away and comes back where it was is the one that the person was asked about. A yes
/// that was given while it was away does not cover it.
#[test]
fn a_yes_covers_what_its_own_question_named() {
    let (world, mut h) = job();
    jaw_of_setup2(&world, &mut h, -30.0);
    more(&world, &mut h, 20.0);
    settled(&world, &mut h);
    program(&world, &mut h).expect_err("the question");
    assert_eq!(waiting(&world), [[JAW, "More"]]);
    yes(&world, &mut h, "Setup1");
    move_to(&world, &mut h, "More", 300.0, 0.0);
    settled(&world, &mut h);
    program(&world, &mut h).expect("the other one is covered");
    move_to(&world, &mut h, "More", 0.0, 0.0);
    settled(&world, &mut h);
    program(&world, &mut h).expect("back at its place");
    move_to(&world, &mut h, "More", 300.0, 0.0);
    move_to(&world, &mut h, JAW, 1.0, 0.0);
    settled(&world, &mut h);
    program(&world, &mut h).expect_err("the first one moved");
    yes(&world, &mut h, "Setup1");
    move_to(&world, &mut h, "More", 0.0, 0.0);
    settled(&world, &mut h);
    program(&world, &mut h).expect_err("this yes was about one jaw");
    assert_eq!(waiting(&world), [[JAW, "More"]]);
}

/// Nobody can say that a shape with a lost number is still the one of the question. So its yes is for the
/// program of that moment, and the yes for a readable jaw beside it stays.
#[test]
fn a_fixture_that_nobody_can_read_asks_again_after_each_change() {
    let (world, mut h) = job();
    let mut lost = at(400.0, 400.0, block(8.0, 8.0, 14.0));
    lost[0].a.x = f64::NAN;
    h.execute(&world, ImportModel::from_mesh("Lost", Mesh::from_facets(lost)));
    h.execute(&world, TagFixture::new(&world, "Lost", Some("Setup2")).expect("the tag"));
    settled(&world, &mut h);
    program(&world, &mut h).expect_err("the question");
    yes(&world, &mut h, "Setup1");
    program(&world, &mut h).expect("the same program");
    floor(&world, 5.5);
    program(&world, &mut h).expect_err("another cut");
    assert_eq!(waiting(&world), [["Lost"]]);
}

/// The file keeps what the yes covers, and no more.
#[test]
fn an_opened_file_has_the_same_answer() {
    let (world, mut h) = job();
    jaw_of_setup2(&world, &mut h, -30.0);
    settled(&world, &mut h);
    program(&world, &mut h).expect_err("the question");
    yes(&world, &mut h, "Setup1");
    let (read, mut again) = reopened(&world);
    floor(&read, 5.5);
    program(&read, &mut again).expect("another cut after the open");
    assert!(questions(&read).iter().all(|q| q.answered));
    more(&read, &mut again, 20.0);
    settled(&read, &mut again);
    program(&read, &mut again).expect_err("another jaw after the open");
    assert_eq!(waiting(&read), [[JAW, "More"]]);
}
