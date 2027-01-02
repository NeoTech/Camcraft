//! #10170: where something can turn the part, each fixture of another setup asks, at each distance. Where
//! nothing turns, the smoothing, a probe and a jet go further than the path. A yes
//! is for the setup of the fixture too, and it never covers a fixture that nobody can read.
//! Provenance: the decision of the lead on pull request #10402 and the findings of its two reviews, as our
//! own jobs (`turned_jobs`).
use super::at_the_post::waiting;
use super::between_cuts::{body, select};
use super::import_into_casting::{JAW, jaw_of_setup2};
use super::no_proof::{document, slot, slow, stock, tool, turned};
use super::one_question::{job, settled, yes};
use super::turn_fixture_casting::{casting, program};
use super::turned_jobs::{Row, STILL, TURNS, finish, posted, punch, rough};
use super::version_into_casting::{at, move_to};
use super::version_places_stock::block;
use super::*;
use camcraft_app::commands::{ActivateSetup, ConfirmFixturesOff, CreateSetup, DeleteEntity, LoadMachine, MoveFixture, SelectPost, TagFixture};
use camcraft_app::commands::operation::ReorderSetup;
use camcraft_app::fixture_elsewhere::{NO_ANSWER, questions};
use camcraft_app::machine::parse_mch;
use camcraft_app::operation::MarkHead;
use camcraft_app::probing::{ProbeDir, ProbeMode};
use camcraft_app::schema::{PostRef, ToolDef};
use flecs_ecs::prelude::*;

type Change = (&'static str, fn(&World, &mut History));

/// Each row has a question about the jaw alone, and no program.
pub(super) fn each_asks(rows: &[Row]) {
    let mut bad = Vec::new();
    for row in rows {
        let (asked, end) = posted(*row);
        if asked != [["Jaw"]] || end.is_ok() {
            bad.push(format!("{}: asks about {asked:?}, {:?}", row.0, end.map(|p| p.len())));
        }
    }
    assert!(bad.is_empty(), "{} of {} rows:\n{}", bad.len(), rows.len(), bad.join("\n"));
}

pub(super) fn asks_nothing(row: Row) {
    let (asked, end) = posted(row);
    assert!(asked.is_empty() && end.is_ok(), "{}: {asked:?}, {end:?}", row.0);
}

#[test]
fn each_fixture_asks_where_something_can_turn_the_part() {
    each_asks(TURNS);
}

/// A lathe asks also for steel 3 m away, and its words do not say that the steel is close.
#[test]
fn a_fixture_far_from_a_lathe_asks_with_words_that_are_true() {
    let (asked, end) = posted(("a lathe", || turned("Lathe", 40.0), (3000.0, 0.0), (10.0, 10.0), (5.0, 15.0)));
    let why = end.expect_err("the question");
    assert!(asked == [["Jaw"]] && why.contains("also of one that stands far away: 'Jaw' (Setup2)") && !why.contains("close to it"), "{why}");
}

#[test]
fn the_smoothing_and_a_jet_go_further_than_the_path() {
    each_asks(STILL);
    let (_, _, at, size, heights) = STILL[0];
    asks_nothing(("the same job with no smoothing", || rough(false), at, size, heights));
    // The marking head stands beside the torch in X only.
    asks_nothing(("a jaw in Y beside a punch", || punch(MarkHead::Marker), (0.0, 150.0), (10.0, 10.0), (0.0, 15.0)));
}

const SMALL: &str = "EM-0400-2FL";

/// A slot in a block of 100 x 60 x 20 mm on a mill with three slides, these other parts, and these sizes of
/// its spindle.
fn on_a_mill(more: &str, spindle: &str) -> (World, History) {
    let text = r#"{"general":{"model":"Mill test","kind":"mill"},"kinematics":{"default":{"parts":[
        {"name":"X","type":"linear"},{"name":"Y","type":"linear"},{"name":"Z","type":"linear","safe_retract":0}MORE,
        {"name":"head","type":"head","spindle":{"max_speed":30000SPINDLE}}]}}}"#;
    let text = text.replace("MORE", more).replace("SPINDLE", spindle);
    let (world, mut h) = document(|w| LoadMachine::new(w, "test.mch".into(), Some(parse_mch(&text).expect("the machine"))).expect("load"));
    select(&world, &mut h, "LinuxCNC");
    stock(&world, &mut h, StockShape::Box { dx: 100.0, dy: 60.0, dz: 20.0 }, -10.0);
    tool(&world, &mut h, SMALL);
    slot(&world, &mut h, "Slot", SMALL, [-35.0, 0.0], (10.0, 30.0));
    (world, h)
}

const BODY: &str = r#","body_diameter":80.0,"body_length":60.0"#;
const AT: (f64, f64) = (400.0, 0.0);
const SIZE: (f64, f64) = (10.0, 10.0);
const LOW: (f64, f64) = (-5.0, 5.0);

/// The usual job: three slides, and a jaw of another setup 350 mm beside the work.
#[test]
fn a_mill_with_three_slides_asks_nothing_about_a_far_jaw() {
    asks_nothing(("a stated spindle", || on_a_mill("", BODY), AT, SIZE, LOW));
    asks_nothing(("no stated spindle", || on_a_mill("", ""), AT, SIZE, LOW));
    asks_nothing((
        "a head that tilts",
        || on_a_mill(r#",{"name":"B","type":"rotary","axis":[0,1,0],"parts":[{"name":"nose","type":"head"}]}"#, BODY),
        AT,
        SIZE,
        LOW,
    ));
}

/// A part of the machine that the reader does not know can be a table that turns.
#[test]
fn a_part_of_the_machine_that_nobody_knows_is_no_proof() {
    each_asks(&[
        ("another word for a rotary", || on_a_mill(r#",{"name":"A","type":"rotation","axis":[1,0,0]}"#, BODY), AT, SIZE, LOW),
        ("a part with no type", || on_a_mill(r#",{"name":"A"}"#, BODY), AT, SIZE, LOW),
        ("a rotary with no name", || on_a_mill(r#",{"type":"rotary","axis":[1,0,0]}"#, BODY), AT, SIZE, LOW),
        ("a part list that is no list", || on_a_mill(r#",{"name":"base","type":"table","parts":{"name":"A","type":"rotary"}}"#, BODY), AT, SIZE, LOW),
    ]);
}

/// The machine does not state the size of its spindle. The report names a tall jaw 350 mm beside the work, and
/// not a low one: no question (the decision on the pull request).
#[test]
fn the_report_names_tall_steel_that_a_head_with_no_stated_size_can_meet() {
    for (spindle, heights, named) in [("", (-5.0, 300.0), true), ("", LOW, false), (BODY, (-5.0, 300.0), false)] {
        let (world, mut h) = on_a_mill("", spindle);
        body(&world, &mut h, "Jaw", AT, SIZE, heights);
        finish(&world, &mut h).expect("no question");
        let said = posting::verification_report(&world).not_judged.unwrap_or_default();
        let line = said.split("; ").find(|l| l.starts_with("the spindle head was not read against these fixtures of other setups"));
        assert_eq!(line.is_some_and(|l| l.ends_with("'Jaw' (Setup2)")), named, "{spindle}, {heights:?}: {said}");
    }
}

/// A size of the holder that is no number.
#[test]
fn a_number_that_is_none_makes_each_fixture_near() {
    for length in [false, true] {
        let (world, mut h) = on_a_mill("", BODY);
        let holder = model::find_by_name(&world, SMALL).expect("the tool");
        let mut def = holder.entity_view(&world).try_get::<&ToolDef>(Clone::clone).expect("its sizes");
        *(if length { &mut def.tool.holder_len } else { &mut def.tool.holder_d }) = f64::NAN;
        holder.entity_view(&world).set(def);
        body(&world, &mut h, "Jaw", AT, SIZE, LOW);
        let end = finish(&world, &mut h);
        assert_eq!(waiting(&world), [["Jaw"]], "the length {length}: {end:?}");
    }
}

/// The probe expects a face at Z0 beside the block, and goes on by its overtravel when it finds nothing.
fn measured(overtravel: f64) -> Vec<Vec<String>> {
    let (world, mut h) = document(|w| LoadMachine::builtin(w, "VMC 3-axis").expect("the machine"));
    select(&world, &mut h, "LinuxCNC");
    stock(&world, &mut h, StockShape::Box { dx: 40.0, dy: 40.0, dz: 10.0 }, 0.0);
    h.execute(&world, AddTool::new(&world, "PROBE-4", camcraft_app::tools::probe_tool(4.0, 30.0)).expect("the probe"));
    let params = OpParams::Probe {
        clearance_z: Height::fixed(30.0),
        mode: ProbeMode::Face,
        dir: ProbeDir::ZNeg,
        dir_y: ProbeDir::YPos,
        target: [30.0, 0.0, 0.0],
        radius: 0.0,
        size: [0.0, 0.0],
        approach: 5.0,
        overtravel,
        backoff: 1.0,
        fast_feed: 300.0,
        slow_feed: 30.0,
        depth: 3.0,
        inset: 5.0,
        set_wcs: None,
        tolerance: 0.5,
    };
    h.execute(&world, CreateOperation::new(&world, "Measure", "PROBE-4", SrcRef::Stock, params).expect("the measure"));
    body(&world, &mut h, "Jaw", (30.0, 0.0), SIZE, (-10.0, -3.0));
    let _ = finish(&world, &mut h);
    waiting(&world)
}

#[test]
fn a_probe_goes_to_the_end_of_its_overtravel() {
    assert_eq!(measured(5.0), [["Jaw"]], "the probe goes to Z-5");
    assert!(measured(1.0).is_empty(), "the probe goes to Z-1");
}

/// The stock is made from `blank`, and the slot goes into it. The steel is then this much over that stock.
fn blank(on_part: bool, up: f64) -> (Vec<Vec<String>>, Result<String, String>) {
    let (world, mut h) = casting();
    super::turn_casting::floor(&world, 6.0);
    if on_part {
        let e = model::find_by_name(&world, "Slot").expect("the slot");
        let mut op = model::operation_of(&world, &e).expect("params");
        op.src = SrcRef::Entity("part".into());
        e.entity_view(&world).set(op);
    }
    h.execute(&world, TagFixture::new(&world, "blank", Some("Setup2")).expect("the tag"));
    if up != 0.0 {
        let to = Location { pos: Point3::new(0.0, 0.0, up), ..Default::default() };
        h.execute(&world, MoveFixture::new(&world, "blank", to).expect("the move"));
    }
    settled(&world, &mut h);
    let end = program(&world, &mut h);
    (waiting(&world), end)
}

/// The cut goes into the stock on purpose, and the steel is not there any more when it moved.
#[test]
fn a_fixture_that_the_stock_is_made_from_asks_when_it_stands_beside_that_stock() {
    for on_part in [true, false] {
        let (asked, end) = blank(on_part, 0.0);
        assert!(asked.is_empty() && end.is_ok(), "at its place, on the part {on_part}: {asked:?}, {end:?}");
        for up in [30.0, 0.1] {
            let (asked, end) = blank(on_part, up);
            assert!(asked == [["blank"]] && end.is_err(), "up by {up}, on the part {on_part}: {asked:?}, {end:?}");
        }
    }
}

/// The yes was about a jaw of a setup that runs later. In another setup, or before this one, it can be on the
/// machine.
#[test]
fn a_yes_is_for_the_setup_of_the_fixture_and_its_place_in_the_order() {
    let changes: [Change; 2] = [
        ("a tag of another setup", |w, h| h.execute(w, TagFixture::new(w, JAW, Some("Setup3")).expect("the tag"))),
        ("its setup before this one", |w, h| h.execute(w, ReorderSetup::new(w, "Setup2", 0).expect("the order"))),
    ];
    for (what, change) in changes {
        let (world, mut h) = job();
        jaw_of_setup2(&world, &mut h, -30.0);
        h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup3"));
        h.execute(&world, ActivateSetup::new(&world, Some("Setup1")).expect("activate"));
        settled(&world, &mut h);
        program(&world, &mut h).expect_err("the question");
        yes(&world, &mut h, "Setup1");
        program(&world, &mut h).expect("posts after the yes");
        change(&world, &mut h);
        settled(&world, &mut h);
        let end = program(&world, &mut h);
        assert!(end.is_err() && waiting(&world) == [[JAW]], "{what}: {:?}, {:?}", waiting(&world), end.map(|p| p.len()));
    }
}

/// A jaw with no facet, or with a number that is none. A yes for it alone is refused by its name.
fn unreadable(empty: bool) -> (World, History) {
    let (world, mut h) = job();
    h.execute(&world, LoadMachine::builtin(&world, "VMC 3-axis").expect("the machine"));
    h.execute(&world, SelectPost::new(&world, PostRef::Named("LinuxCNC".into())).expect("the post"));
    slow(&world);
    let mut lost = at(-30.0, 0.0, block(8.0, 8.0, 14.0));
    lost[0].a.x = f64::NAN;
    if empty {
        lost.clear();
    }
    h.execute(&world, ImportModel::from_mesh("Lost", Mesh::from_facets(lost)));
    h.execute(&world, TagFixture::new(&world, "Lost", Some("Setup2")).expect("the tag"));
    settled(&world, &mut h);
    let why = program(&world, &mut h).expect_err("the question");
    assert!(why.contains("No yes covers 'Lost' (Setup2)") && !why.contains(NO_ANSWER), "{why}");
    let refused = ConfirmFixturesOff::yes(&world, "Setup1").map(|_| ()).expect_err("no yes for it alone").to_string();
    assert!(refused.contains("'Lost'"), "{refused}");
    (world, h)
}

/// A yes for a readable jaw beside it does not cover it: not now, and not after a move, a machine or a post.
#[test]
fn no_yes_covers_a_fixture_that_nobody_can_read() {
    let changes: [Change; 4] = [
        ("nothing", |_, _| {}),
        ("a move", |w, h| move_to(w, h, "Lost", 50.0, 0.0)),
        ("a machine", |w, h| h.execute(w, LoadMachine::builtin(w, "Tormach 770M").expect("the machine"))),
        ("a post", |w, h| h.execute(w, SelectPost::new(w, PostRef::Named("Grbl 1.1".into())).expect("the post"))),
    ];
    for empty in [true, false] {
        for (what, change) in changes {
            let (world, mut h) = unreadable(empty);
            jaw_of_setup2(&world, &mut h, -30.0);
            settled(&world, &mut h);
            let why = program(&world, &mut h).expect_err("both of them");
            assert!(why.contains("No yes covers 'Lost' (Setup2):") && why.contains(NO_ANSWER), "{why}");
            let command = ConfirmFixturesOff::yes(&world, "Setup1").expect("the jaw can have a yes");
            assert_eq!(command.fixtures().iter().map(|f| f.fixture.as_str()).collect::<Vec<_>>(), [JAW]);
            h.execute(&world, command);
            change(&world, &mut h);
            settled(&world, &mut h);
            let end = program(&world, &mut h);
            let waits = questions(&world).iter().any(|q| !q.answered && q.uncovered().any(|f| f.fixture == "Lost"));
            assert!(end.is_err() && waits, "empty {empty}, {what}: {:?}", end.map(|p| p.len()));
            h.execute(&world, DeleteEntity::new(&world, "Lost").expect("the way out"));
            settled(&world, &mut h);
            program(&world, &mut h).unwrap_or_else(|why| panic!("empty {empty}, {what}: posts with no such fixture: {why}"));
        }
    }
}
