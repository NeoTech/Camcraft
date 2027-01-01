//! #10170: the post asks one question for a setup when a fixture of another setup stands where
//! that setup cuts. The check reads the state at the post, so each step that can bring the pair
//! there is one row: the rows are the reproductions of the issues that each closed one step.
//! Provenance: the decision on the issue, over the job of `turn_fixture_casting`.
use super::at_the_post::{slot_at, waiting};
use super::casting_round_a_jaw::{casting_of, casting_to, jaw_at, turn};
use super::import_into_casting::{JAW, jaw, jaw_of_setup2, plain_jaw, source, tag_for};
use super::turn_casting::{floor, reviewed};
use super::turn_fixture_casting::{casting, program};
use super::version_into_casting::{at, end_and_middle, import_over, insert_plate_in, insert_vise_in, move_to, reopened};
use super::version_places::{own_notes, update};
use super::version_places_stock::block;
use super::*;
use camcraft_app::commands::{
    ActivateSetup, ConfirmFixturesOff, CreatePatternFolder, CreateSetup, DeleteEntity, ImportFixture, MoveFixture, MoveModel, SetOperationSetup, SetStockSourceOnly, SetVise, TagFixture,
};
use camcraft_app::fixture_elsewhere::{NO_ANSWER, questions};
use camcraft_app::schema::{PatternKind, PatternOrder};
use camcraft_app::vise;

const FAR: Point3 = Point3 { x: 400.0, y: 400.0, z: 0.0 };

/// The job with the tool down to Z6. The top of a jaw is at Z7, and the slot is at X-30.
pub(super) fn job() -> (World, History) {
    let (world, h) = casting();
    floor(&world, 6.0);
    (world, h)
}

/// The notes of the steps are answered, so only the question can hold the post.
pub(super) fn settled(world: &World, h: &mut History) {
    reviewed(world, h);
    // A box is made from no model, and needs no mark.
    if let Ok(mark) = SetStockSourceOnly::new(world, true) {
        h.execute(world, mark);
    }
}

pub(super) fn yes(world: &World, h: &mut History, setup: &str) {
    h.execute(world, ConfirmFixturesOff::yes(world, setup).expect("a question that waits"));
}

/// Is the post held by the question about this fixture of Setup2?
pub(super) fn held(world: &World, h: &mut History, body: &str) -> bool {
    program(world, h).is_err_and(|why| why.contains(&format!("where Setup1 cuts: '{body}' (Setup2)")) && why.contains(NO_ANSWER)) && waiting(world) == [[body.to_owned()]]
}

/// Where a body of CamCraft must stand to end at X`end`, with its middle at Y0 and its top at Z`top`.
fn ends_at(world: &World, body: &str, end: f64, top: f64) -> Point3 {
    let facets = model::facets_of(world, &model::find_by_name(world, body).expect("the body")).expect("its shape");
    let (reach, middle) = end_and_middle(&facets);
    let high = facets.iter().flat_map(|t| [t.a.z, t.b.z, t.c.z]).fold(f64::NEG_INFINITY, f64::max);
    Point3::new(end - reach, -middle, top - high)
}

fn stand(world: &World, h: &mut History, body: &str, pos: Point3) {
    h.execute(world, MoveFixture::new(world, body, Location { pos, ..Default::default() }).expect("the move"));
}

fn to_setup(world: &World, h: &mut History, setup: &str) {
    h.execute(world, SetOperationSetup::new(world, "Slot", Some(setup)).expect("the setup of the slot"));
}

/// A box where the casting is, `long` in X, and no casting.
fn boxed(world: &World, h: &mut History, long: f64) {
    let at = Location { pos: Point3::new(0.0, 0.0, -10.0), ..Default::default() };
    h.execute(world, SetStock::new(world, StockShape::Box { dx: long, dy: 60.0, dz: 20.0 }, at).expect("the box"));
}

/// Brings the fixture there and gives its name.
type Brings = fn(&World, &mut History) -> String;

fn rows() -> Vec<(&'static str, Brings)> {
    vec![
        ("the first import (#10018)", |w, h| { jaw_of_setup2(w, h, -30.0); JAW.into() }),
        ("a move (#10018)", |w, h| { jaw_of_setup2(w, h, -80.0); move_to(w, h, JAW, 50.0, 0.0); JAW.into() }),
        ("a new version (#10018)", |w, h| { jaw_of_setup2(w, h, -80.0); update(w, h, JAW, jaw(-30.0)); JAW.into() }),
        ("an import over a body with no tag (#10015)", |w, h| { plain_jaw(w, h, -80.0); import_over(w, h, JAW, jaw(-30.0)); JAW.into() }),
        ("a jaw in the place of a vise (#9881)", |w, h| {
            let body = insert_vise_in(w, h, "Setup2", FAR);
            update(w, h, &body, at(-80.0 - FAR.x, -FAR.y, block(8.0, 8.0, 14.0)));
            move_to(w, h, &body, FAR.x + 50.0, FAR.y);
            body
        }),
        ("a tag (#10060)", |w, h| { plain_jaw(w, h, -30.0); tag_for(w, h, "Setup2"); JAW.into() }),
        ("a tag of another setup (#10060)", |w, h| { plain_jaw(w, h, -30.0); tag_for(w, h, "Setup1"); tag_for(w, h, "Setup2"); JAW.into() }),
        ("a jaw below an operation on the part (#10111)", |w, h| { source(w, "part"); jaw_of_setup2(w, h, -80.0); move_to(w, h, JAW, 50.0, 0.0); JAW.into() }),
        // A slot on the stock goes along with it, and one on the part stays.
        ("the casting moves (#10144)", |w, h| { source(w, "part"); slot_at(w, -80.0, 0.0); jaw_of_setup2(w, h, -80.0); casting_to(w, h, -40.0); JAW.into() }),
        ("a larger casting (#10144)", |w, h| { slot_at(w, -80.0, 0.0); jaw_of_setup2(w, h, -80.0); casting_of(w, h, 180.0); JAW.into() }),
        ("a turn of the setup (#10144)", |w, h| { jaw_at(w, h, 0.0, -42.0, "Setup2"); turn(w, h, "Setup1", 90.0); slot_at(w, 0.0, -42.0); JAW.into() }),
        ("an insert (#10163)", |w, h| {
            let body = insert_plate_in(w, h, "Setup2", FAR);
            let pos = ends_at(w, &body, -25.0, 7.0);
            assert!(h.undo(w), "the insert far away");
            insert_plate_in(w, h, "Setup2", pos)
        }),
        ("a new stock (#10166)", |w, h| {
            slot_at(w, -80.0, 0.0);
            jaw_of_setup2(w, h, -80.0);
            boxed(w, h, 180.0);
            h.execute(w, DeleteEntity::new(w, "blank").expect("no casting"));
            JAW.into()
        }),
        ("an operation that comes to the setup (#10182)", |w, h| { to_setup(w, h, "Setup2"); jaw_of_setup2(w, h, -30.0); to_setup(w, h, "Setup1"); JAW.into() }),
        ("a tag of a vise (#10171)", |w, h| {
            let body = insert_vise_in(w, h, "Setup1", FAR);
            let pos = ends_at(w, &body, -25.0, 7.0);
            stand(w, h, &body, pos);
            h.execute(w, TagFixture::new(w, &body, Some("Setup2")).expect("the tag"));
            body
        }),
        ("a larger vise (#10171)", |w, h| {
            let body = insert_vise_in(w, h, "Setup2", FAR);
            let pos = ends_at(w, &body, -55.0, 7.0);
            stand(w, h, &body, pos);
            h.execute(w, SetVise::new(w, &body, vise::size("8 in").expect("size").half_open()).expect("the larger vise"));
            let pos = ends_at(w, &body, -25.0, 7.0);
            stand(w, h, &body, pos);
            body
        }),
        ("a body that is no closed solid (#10199)", |w, h| {
            // Between the top of the slot and its floor.
            let sheet = [Triangle::new(Point3::new(-150.0, -120.0, 8.0), Point3::new(-150.0, 120.0, 8.0), Point3::new(0.0, 0.0, 8.0))];
            let import = ImportModel::from_mesh("Sheet", Mesh::from_facets(sheet.to_vec()));
            h.execute(w, ImportFixture::new(w, import, Some("Setup2")).expect("the sheet"));
            "Sheet".into()
        }),
        ("the casting moves onto a plate (#10213)", |w, h| {
            slot_at(w, -80.0, 0.0);
            let body = insert_plate_in(w, h, "Setup2", FAR);
            let pos = ends_at(w, &body, -70.0, 7.0);
            stand(w, h, &body, pos);
            casting_to(w, h, -40.0);
            body
        }),
        // The operation goes with its part, and the stock and the jaw stand still.
        ("a turn takes the operation onto a jaw (#10237)", |w, h| {
            source(w, "part");
            slot_at(w, 30.0, 0.0);
            boxed(w, h, 100.0);
            h.execute(w, DeleteEntity::new(w, "blank").expect("no casting"));
            jaw_of_setup2(w, h, -30.0);
            turn(w, h, "Setup1", 180.0);
            JAW.into()
        }),
        ("a move of the part takes the operation onto a jaw (#10237)", |w, h| {
            source(w, "part");
            slot_at(w, 30.0, 0.0);
            jaw_of_setup2(w, h, -30.0);
            let to = Location { pos: Point3::new(-60.0, 0.0, 0.0), ..Default::default() };
            h.execute(w, MoveModel::new(w, "part", to).expect("move the part"));
            JAW.into()
        }),
        // The two ways to a program through a fixture in the pre-read of #10208. The old path (Z9)
        // is clear of the plate, whose top is at Z8, and the new one (Z6) is not.
        ("an old path that is clear when the plate comes (#10171)", |w, h| {
            boxed(w, h, 100.0);
            h.execute(w, DeleteEntity::new(w, "blank").expect("no casting"));
            settled(w, h);
            floor(w, 9.0);
            program(w, h).expect("posts with no fixture");
            floor(w, 6.0);
            let body = insert_plate_in(w, h, "Setup2", FAR);
            let pos = ends_at(w, &body, -25.0, 8.0);
            stand(w, h, &body, pos);
            assert!(waiting(w).is_empty() && posting::post_setup_unwritten(w).is_err(), "the old path has its own refusal");
            body
        }),
        // The slot runs out of the stock, whose side is at X-50, into a jaw that only touches it.
        ("a jaw against the stock (#10171)", |w, h| { slot_at(w, -52.0, 0.0); jaw_of_setup2(w, h, -54.0); JAW.into() }),
        ("an import of another shape over a jaw of Setup1 against the stock (#10171)", |w, h| {
            slot_at(w, -52.0, 0.0);
            plain_jaw(w, h, -54.0);
            tag_for(w, h, "Setup1");
            assert!(program(w, h).is_err() && waiting(w).is_empty(), "the strike check of Setup1");
            let import = ImportModel::from_mesh(JAW, Mesh::from_facets(at(-54.0, 0.0, block(8.0, 9.0, 14.0))));
            h.execute(w, ImportFixture::new(w, import, Some("Setup2")).expect("the import"));
            JAW.into()
        }),
        ("a jaw 1 mm beside the stock", |w, h| { slot_at(w, -52.0, 0.0); jaw_of_setup2(w, h, -55.0); JAW.into() }),
        ("a copy of a pattern", |w, h| {
            slot_at(w, 0.0, 0.0);
            let kind = PatternKind::Linear { dir: [-1.0, 0.0, 0.0], count: 2, spacing: 30.0 };
            h.execute(w, CreatePatternFolder::new(w, &kind, PatternOrder::ByTool, &["Slot".into()]).expect("the folder"));
            jaw_of_setup2(w, h, -30.0);
            JAW.into()
        }),
    ]
}

/// No program before the yes. After it the program posts, also with a new path, after a save and
/// an open, and after an undo and a redo. A move of the fixture asks again, and its undo does not.
#[test]
fn each_way_to_a_fixture_of_another_setup_asks_one_time() {
    let mut bad = Vec::new();
    for (what, brings) in rows() {
        let (world, mut h) = job();
        let body = brings(&world, &mut h);
        settled(&world, &mut h);
        if !held(&world, &mut h, &body) {
            bad.push(format!("{what}: not held: {:?}, {:?}", waiting(&world), program(&world, &mut h).map(|p| p.len())));
            continue;
        }
        let (read, mut again) = reopened(&world);
        let mut wrong = Vec::new();
        if !held(&read, &mut again, &body) {
            wrong.push("the opened file is not held");
        }
        yes(&world, &mut h, "Setup1");
        let first = posting::post_setup_unwritten(&world).map(|p| p.program).map_err(|e| e.to_string());
        if first.is_err() {
            bad.push(format!("{what}: after the yes: {first:?}"));
            continue;
        }
        let (read, mut again) = reopened(&world);
        if program(&read, &mut again) != first {
            wrong.push("the opened file lost the answer");
        }
        if !(h.undo(&world) && waiting(&world).len() == 1 && h.redo(&world) && waiting(&world).is_empty()) {
            wrong.push("undo and redo of the answer");
        }
        if program(&world, &mut h) != first {
            wrong.push("the same path again asks");
        }
        let place = model::transform_of(&world, &model::find_by_name(&world, &body).expect("the body")).unwrap_or_default().pos;
        let moves = |h: &mut History| stand(&world, h, &body, Point3::new(place.x - 1.0, place.y, place.z));
        moves(&mut h);
        if !(h.undo(&world) && posting::post_setup_unwritten(&world).is_ok()) {
            wrong.push("the undo of the move asks");
        }
        moves(&mut h);
        // The jaw stood in the stock and can be what is cut, so its move has a note too.
        settled(&world, &mut h);
        if !held(&world, &mut h, &body) {
            wrong.push("a move of the fixture does not ask again");
        }
        if !wrong.is_empty() {
            bad.push(format!("{what}: {wrong:?}"));
        }
    }
    assert!(bad.is_empty(), "{} rows:\n{}", bad.len(), bad.join("\n"));
}

/// The job of the decision: Setup1 has five cuts, and three jaws of two later setups are in them.
fn five_cuts() -> (World, History) {
    let (world, mut h) = job();
    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup3"));
    h.execute(&world, ActivateSetup::new(&world, Some("Setup1")).expect("activate"));
    let first = model::operation_of(&world, &model::find_by_name(&world, "Slot").expect("the slot")).expect("params");
    for (i, x) in [-15.0, 0.0, 15.0, 30.0].into_iter().enumerate() {
        let mut p = first.params.clone();
        let OpParams::Slot { a, b, .. } = &mut p else { panic!("expected Slot") };
        (a.x, b.x) = (x - 4.0, x + 4.0);
        h.execute(&world, CreateOperation::new(&world, &format!("Slot {}", i + 2), &first.tool, SrcRef::Stock, p).expect("a slot"));
    }
    for (name, x, setup) in [("Jaw 1", -30.0, "Setup2"), ("Jaw 2", 0.0, "Setup2"), ("Chuck", 30.0, "Setup3")] {
        let import = ImportModel::from_mesh(name, Mesh::from_facets(jaw(x)));
        h.execute(&world, ImportFixture::new(&world, import, Some(setup)).expect("a jaw"));
    }
    for (name, _) in camcraft_app::setup::operation_order(&world) {
        if !own_notes(&world, &name).is_empty() {
            h.execute(&world, camcraft_app::commands::MarkOperationReviewed::new(&world, &name).expect("review"));
        }
        h.execute(&world, GenerateOperation::new(&world, &name).expect("the path"));
    }
    (world, h)
}

#[test]
fn three_jaws_and_five_cuts_are_one_question() {
    let (world, mut h) = five_cuts();
    let asked = questions(&world);
    assert_eq!(asked.len(), 1, "{asked:?}");
    assert_eq!(
        asked[0].text(),
        "These fixtures of other setups stand where Setup1 cuts: 'Jaw 1' (Setup2), 'Jaw 2' (Setup2), 'Chuck' (Setup3). Are they all off the machine while Setup1 runs?"
    );
    let post = |w: &World| posting::post_setup_unwritten(w).map(|p| p.program).map_err(|e| e.to_string());
    let why = post(&world).expect_err("no answer, no program");
    assert_eq!(why.matches("Are they all off the machine").count(), 1, "{why}");
    yes(&world, &mut h, "Setup1");
    post(&world).expect("one yes for the setup");
    // The answer "no" takes the yes away, and there is no program again.
    h.execute(&world, ConfirmFixturesOff::no(&world, "Setup1").expect("no"));
    assert_eq!(post(&world), Err(why));
}

/// A no gives no file.
#[test]
fn with_no_answer_no_file_is_written() {
    let (world, mut h) = five_cuts();
    let file = std::env::temp_dir().join(format!("camcraft-10170-{}.nc", std::process::id()));
    let _ = std::fs::remove_file(&file);
    assert!(posting::post_setup(&world, &file).is_err() && !file.exists(), "held");
    yes(&world, &mut h, "Setup1");
    posting::post_setup(&world, &file).expect("posts after the yes");
    assert!(file.exists());
    std::fs::remove_file(&file).expect("clean up");
}

/// The answer is for the bodies, the stock and the paths that the person saw, and for nothing else.
#[test]
fn a_change_of_the_state_asks_again_and_another_change_does_not() {
    type Change = fn(&World, &mut History);
    let rows: [(&str, Change, bool); 8] = [
        ("a deeper cut", |w, _| floor(w, 5.5), true),
        // The same number of moves at another place.
        ("a cut 1 mm beside the old one", |w, _| slot_at(w, -29.0, 0.0), true),
        ("another shape of the jaw", |w, h| update(w, h, JAW, at(-30.0, 0.0, block(9.0, 8.0, 14.0))), true),
        ("another stock", |w, h| casting_of(w, h, 104.0), true),
        ("a second jaw in the slot", |w, h| h.execute(w, ImportFixture::new(w, ImportModel::from_mesh("More", Mesh::from_facets(jaw(-26.0))), Some("Setup2")).expect("a jaw")), true),
        ("a jaw in the stock that no cut meets", |w, h| h.execute(w, ImportFixture::new(w, ImportModel::from_mesh("More", Mesh::from_facets(jaw(20.0))), Some("Setup2")).expect("a jaw")), true),
        ("a jaw far from the work", |w, h| h.execute(w, ImportFixture::new(w, ImportModel::from_mesh("More", Mesh::from_facets(jaw(200.0))), Some("Setup2")).expect("a jaw")), false),
        ("the turn of the other setup", |w, h| turn(w, h, "Setup2", 90.0), false),
    ];
    let mut bad = Vec::new();
    for (what, change, asks) in rows {
        let (world, mut h) = job();
        jaw_of_setup2(&world, &mut h, -30.0);
        settled(&world, &mut h);
        program(&world, &mut h).expect_err("the question");
        yes(&world, &mut h, "Setup1");
        change(&world, &mut h);
        settled(&world, &mut h);
        let end = program(&world, &mut h);
        if waiting(&world).is_empty() == asks || end.is_ok() == asks {
            bad.push(format!("{what}: {:?}, {:?}", waiting(&world), end.map(|p| p.len())));
        }
    }
    assert!(bad.is_empty(), "{} rows:\n{}", bad.len(), bad.join("\n"));
}

/// Each fixture that is near asks, also where no cut meets it: nobody reads the program, so nobody can say
/// that it is clear. After the yes the program is the one of the same job with no fixture. The own jaw of the
/// setup and a jaw further out than the tool reaches ask nothing.
#[test]
fn a_fixture_that_no_cut_meets_asks_where_it_is_near() {
    let rows: [(&str, bool, Brings); 6] = [
        ("one setup, with its own jaw", false, |w, h| { plain_jaw(w, h, -80.0); tag_for(w, h, "Setup1"); JAW.into() }),
        ("a jaw in the stock beside the cut", true, |w, h| { jaw_of_setup2(w, h, 0.0); JAW.into() }),
        ("a jaw beside the stock", false, |w, h| { jaw_of_setup2(w, h, -80.0); JAW.into() }),
        ("a jaw that only touches the stock, and no cut goes there", true, |w, h| { jaw_of_setup2(w, h, -54.0); JAW.into() }),
        ("a vise of the next setup below the cut", true, |w, h| {
            let body = insert_vise_in(w, h, "Setup2", FAR);
            let pos = ends_at(w, &body, 60.0, 5.0);
            stand(w, h, &body, pos);
            body
        }),
        ("a plate of the next setup below the cut", true, |w, h| {
            let body = insert_plate_in(w, h, "Setup2", FAR);
            let pos = ends_at(w, &body, 150.0, 5.0);
            stand(w, h, &body, pos);
            body
        }),
    ];
    let mut bad = Vec::new();
    for (what, asks, brings) in rows {
        let (world, mut h) = job();
        let clear = program(&world, &mut h).expect("posts with no fixture");
        let (world, mut h) = job();
        brings(&world, &mut h);
        settled(&world, &mut h);
        let held = program(&world, &mut h).is_err();
        let waits = !waiting(&world).is_empty();
        if waits {
            yes(&world, &mut h, "Setup1");
        }
        let end = program(&world, &mut h);
        if (held, waits) != (asks, asks) || end.as_ref() != Ok(&clear) {
            bad.push(format!("{what}: held={held}, a question={waits}, then {:?}", end.err()));
        }
    }
    assert!(bad.is_empty(), "{} rows:\n{}", bad.len(), bad.join("\n"));
}

/// An answer needs a question, and a "no" needs a yes that is stored.
#[test]
fn an_answer_with_no_question_is_refused_by_name() {
    let (world, mut h) = job();
    program(&world, &mut h).expect("no fixture");
    for (name, says) in [("Setup1", "Setup1"), ("Setup9", "Setup9")] {
        for made in [ConfirmFixturesOff::yes(&world, name), ConfirmFixturesOff::no(&world, name)] {
            assert!(made.is_err_and(|e| e.to_string().contains(says)), "{name}");
        }
    }
    jaw_of_setup2(&world, &mut h, -30.0);
    settled(&world, &mut h);
    program(&world, &mut h).expect_err("the question");
    yes(&world, &mut h, "Setup1");
    assert!(ConfirmFixturesOff::yes(&world, "Setup1").is_err(), "it is answered");
    // An old path: the person cannot say yes to it.
    floor(&world, 5.5);
    assert!(ConfirmFixturesOff::yes(&world, "Setup1").is_err(), "the path is old");
}
