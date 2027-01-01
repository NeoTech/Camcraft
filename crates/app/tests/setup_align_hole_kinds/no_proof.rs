//! #10170: a near fixture of another setup asks for each kind of work: a lathe, turning on a mill-turn, a
//! wire machine, a table that is turned by its post and not by a path, and a milling job that is clear of
//! it, whatever its machine, post, option or stop is. The control: the same fixture far away asks nothing.
//! Provenance: the cases of the third pre-read of pull request #10402, as our own jobs.
use super::between_cuts::{body, made, select};
use super::version_places_stock::block;
use super::*;
use camcraft_app::commands::{ActivateSetup, AddProgramEntry, CreateSetup, LoadMachine, SelectPost, SetPostScriptOptions, SetSetupPost, SetSetupWcsFromPivot, SetStockSourceOnly};
use camcraft_app::fixture_elsewhere::NO_ANSWER;
use camcraft_app::machine::parse_mch;
use camcraft_app::operation::{WireContourOp, WireSide};
use camcraft_app::path_picks::{PathPick, PathPicks};
use camcraft_app::post::AfterOperation;
use camcraft_app::post::options::OptionValue;
use camcraft_app::schema::{PostRef, PostScriptOptions, ToolDef};
use flecs_ecs::prelude::*;
use std::collections::BTreeMap;

const INSERT: &str = "TN-1600-0R8";

/// Setup1 is active, and Setup2 holds the fixture.
pub(super) fn document(load: impl FnOnce(&World) -> LoadMachine) -> (World, History) {
    let (world, mut h) = (new_world(), History::default());
    let machine = load(&world);
    h.execute(&world, machine);
    for _ in 0..2 {
        h.execute(&world, CreateSetup::new(&world, None, None).expect("a setup"));
    }
    h.execute(&world, ActivateSetup::new(&world, Some("Setup1")).expect("activate"));
    (world, h)
}

pub(super) fn stock(world: &World, h: &mut History, shape: StockShape, z: f64) {
    let at = Location { pos: Point3::new(0.0, 0.0, z), ..Default::default() };
    h.execute(world, SetStock::new(world, shape, at).expect("the stock"));
}

pub(super) fn tool(world: &World, h: &mut History, name: &str) {
    let tool = catalog().into_iter().find(|(n, _)| *n == name).map(|(_, t)| t).expect("the tool");
    h.execute(world, AddTool::new(world, name, tool).expect("add the tool"));
}

/// A closed bar about Z, by its radius at each height.
pub(super) fn revolved(meridian: &[(f64, f64)]) -> Mesh {
    let p = |j: usize, r: f64, z: f64| {
        let (sin, cos) = (std::f64::consts::TAU * (j % 24) as f64 / 24.0).sin_cos();
        Point3::new(r * cos, r * sin, z)
    };
    let mut f = Vec::new();
    for w in meridian.windows(2) {
        let ((ra, za), (rb, zb)) = (w[0], w[1]);
        for j in 0..24 {
            let (a1, a2, b1, b2) = (p(j, ra, za), p(j + 1, ra, za), p(j, rb, zb), p(j + 1, rb, zb));
            if ra > 0.0 {
                f.push(Triangle::new(a1, a2, b2));
            }
            if rb > 0.0 {
                f.push(Triangle::new(a1, b2, b1));
            }
        }
    }
    Mesh::from_facets(f)
}

/// A bar of 50 mm from Z0 to Z30 with a neck at its top: the face, and the neck down to Z24.
pub(super) fn turned(machine: &str, clear: f64) -> (World, History) {
    let (world, mut h) = document(|w| LoadMachine::builtin(w, machine).expect("the machine"));
    select(&world, &mut h, "Fanuc Lathe");
    let bar = [(0.0, 0.0), (25.0, 0.0), (25.0, 24.0), (20.0, 24.0), (20.0, 28.0), (0.0, 28.0)];
    h.execute(&world, ImportModel::from_mesh("bar", revolved(&bar)));
    stock(&world, &mut h, StockShape::Cylinder { diameter: 50.0, height: 30.0 }, 0.0);
    tool(&world, &mut h, INSERT);
    let clear = Height::fixed(clear);
    let face = OpParams::Facing {
        tolerance: 0.05,
        clearance_z: clear,
        top_z: Height::fixed(30.0),
        bottom_z: Height::fixed(28.0),
        stepdown: 1.0,
        feed: 150.0,
        plunge_feed: 80.0,
        picks: Default::default(),
    };
    let neck = OpParams::ProfileRough {
        tolerance: 0.05,
        clearance_z: clear,
        top_z: Height::fixed(28.0),
        bottom_z: Height::fixed(24.0),
        stepdown: 1.0,
        stock_to_leave: 0.25,
        feed: 150.0,
        plunge_feed: 80.0,
        picks: Default::default(),
    };
    for (name, params) in [("Face", face), ("Neck", neck)] {
        h.execute(&world, CreateOperation::new(&world, name, INSERT, SrcRef::Entity("bar".into()), params).expect("the operation"));
    }
    (world, h)
}

/// A plate of 100 x 60 x 20 mm, from Z0 to Z20, with a punch of 20 mm square cut out at each X.
pub(super) fn wire(xs: [f64; 2]) -> (World, History) {
    let (world, mut h) = document(|w| LoadMachine::builtin(w, "Sodick ALC400G").expect("the machine"));
    select(&world, &mut h, "Sodick Wire EDM (Mark 21)");
    stock(&world, &mut h, StockShape::Box { dx: 100.0, dy: 60.0, dz: 20.0 }, 0.0);
    h.execute(&world, AddTool::new(&world, "EDM-W025", camcraft_app::wire_tools::wire_tool(0.25)).expect("the wire"));
    let text = posting::builtin_machine_text("Sodick ALC400G").expect("the machine");
    let text: serde_json::Value = serde_json::from_str(text).expect("json");
    let rough = text["edm"]["conditions"].as_array().expect("conditions").iter().find(|c| c["role"] == "rough").expect("a rough cut");
    for (name, x) in [("left", xs[0]), ("right", xs[1])] {
        let slug = moved(block(20.0, 20.0, 20.0), Point3::new(x, 0.0, 10.0), [0.0, 0.0, 0.0, 1.0]);
        h.execute(&world, ImportModel::from_mesh(name, Mesh::from_facets(slug)));
        let start = PathPick::xy(camcraft_app::geo2d::Point2::new(x, 20.0));
        let op = WireContourOp {
            overlap: 0.0,
            lead_arc_radius: None,
            compensation: Default::default(),
            top_z: Height::fixed(20.0),
            bottom_z: Height::fixed(0.0),
            condition: rough["id"].as_str().expect("its name").into(),
            side: WireSide::Punch,
            picks: PathPicks { start: vec![start], exit: Vec::new(), tabs: Vec::new() },
            tabs: None,
            capture: true,
            both_pieces_restrained: false,
            stock_centered_in_xy_travel: false,
            taper_deg: 0.0,
            four_axis: None,
            burnout: None,
            clearance: operation::DEFAULT_CLEARANCE,
            skims: Vec::new(),
            sharp_corners: false,
        };
        let made = CreateOperation::new(&world, &format!("Cut {name}"), "EDM-W025", SrcRef::Entity(name.into()), OpParams::WireContour(op));
        h.execute(&world, made.expect("the cut"));
    }
    (world, h)
}

/// A made-up trunnion: A about X carries B about Z, and the post turns them from the turn of each setup.
const TRUNNION: &str = r#"{
  "general": { "model": "EXAMPLE TRUNNION MILL", "vendor": "test", "kind": "mill" },
  "kinematics": { "default": { "units": { "length": "mm", "angle": "degrees" }, "parts": [
    { "id": "base", "name": "table", "type": "table", "parts": [
      { "id": "col", "name": "Z", "type": "linear", "travel": { "min": -500.0, "max": 500.0 }, "safe_retract": 0.0, "parts": [
        { "id": "sld", "name": "X", "type": "linear", "travel": { "min": -600.0, "max": 600.0 }, "parts": [
          { "id": "ram", "name": "Y", "type": "linear", "travel": { "min": -300.0, "max": 300.0 } } ] } ] },
      { "id": "cradle", "name": "A", "type": "rotary", "axis": [1.0, 0.0, 0.0], "travel": { "min": -120.0, "max": 120.0 },
        "nose_to_axis": 400.0, "axis_to_table": 300.0, "parts": [ { "id": "platter", "name": "B", "type": "rotary", "axis": [0.0, 0.0, 1.0] } ] },
      { "id": "head", "name": "head", "type": "head", "spindle": { "max_speed": 15000.0 }, "tool_station": { "max_tool_length": 300.0 } } ] } ] } },
  "controller": { "post": "Haas" } }"#;

pub(super) fn trunnion(x: f64, clear: f64) -> (World, History) {
    let (world, mut h) = document(|w| LoadMachine::new(w, "trunnion.mch".into(), Some(parse_mch(TRUNNION).expect("the machine"))).expect("load"));
    select(&world, &mut h, "Haas");
    let index = BTreeMap::from([("trunnionSetups".to_owned(), OptionValue::Str("index".into()))]);
    let options = PostScriptOptions { by_post: BTreeMap::from([("builtin:Haas".to_owned(), index)]) };
    h.execute(&world, SetPostScriptOptions::new(&world, options).expect("the option"));
    h.execute(&world, SetSetupWcsFromPivot::new(&world, "Setup1", Some([0.0; 3])).expect("the pivot"));
    stock(&world, &mut h, StockShape::Box { dx: 40.0, dy: 40.0, dz: 10.0 }, 0.0);
    tool(&world, &mut h, "EM-0400-2FL");
    slot(&world, &mut h, "Slot", "EM-0400-2FL", [x, 0.0], (10.0, clear));
    (world, h)
}

/// A slot of 10 mm along X about this middle, 2 mm deep from Z `top`.
pub(super) fn slot(world: &World, h: &mut History, name: &str, tool: &str, [x, y]: [f64; 2], (top, clear): (f64, f64)) {
    let mut p = retype_params(&contour_params(), OpType::Slot as usize);
    let OpParams::Slot { a, b, width, top_z, bottom_z, clearance_z, retract_z, .. } = &mut p else { panic!("expected Slot") };
    ((a.x, a.y), (b.x, b.y), *width) = ((x - 5.0, y), (x + 5.0, y), if tool == "EM-1000-4FL" { 12.0 } else { 6.0 });
    (*top_z, *bottom_z) = (Height::fixed(top), Height::fixed(top - 2.0));
    (*clearance_z, *retract_z) = (Height::fixed(clear), Some(Height::fixed(top + 2.0)));
    h.execute(world, CreateOperation::new(world, name, tool, SrcRef::Stock, p).expect("the slot"));
}

/// The job, and the fixture of Setup2 by its middle in X and Y, its size and its heights.
type Row = (&'static str, fn() -> (World, History), (f64, f64), (f64, f64), (f64, f64));

/// None: the post asks. Else what it does.
fn no_question((what, job, at, size, heights): Row) -> Option<String> {
    let (world, mut h) = job();
    body(&world, &mut h, "Jaw", at, size, heights);
    // A box is made from no model, and needs no mark.
    if let Ok(mark) = SetStockSourceOnly::new(&world, true) {
        h.execute(&world, mark);
    }
    made(&world, &mut h);
    match posting::post_setup_unwritten(&world).map(|p| p.program).map_err(|e| e.to_string()) {
        Err(why) if why.contains("'Jaw' (Setup2)") && why.contains(NO_ANSWER) => None,
        Err(why) => Some(format!("{what}: another refusal: {why}")),
        Ok(text) => Some(format!("{what}: posts with no question:\n{text}")),
    }
}

fn each_asks(rows: &[Row]) {
    let bad: Vec<String> = rows.iter().filter_map(|r| no_question(*r)).collect();
    assert!(bad.is_empty(), "{} of {} rows:\n{}", bad.len(), rows.len(), bad.join("\n"));
}

#[test]
fn a_jaw_in_the_bar_of_a_lathe_and_of_a_mill_turn() {
    each_asks(&[
        ("lathe", || turned("Lathe", 40.0), (15.0, 0.0), (14.0, 16.0), (10.0, 22.0)),
        ("mill-turn", || turned("Mill-turn", 40.0), (15.0, 0.0), (14.0, 16.0), (10.0, 22.0)),
    ]);
}

#[test]
fn a_clamp_in_the_plate_between_two_wire_cuts() {
    each_asks(&[
        ("in the plate", || wire([-35.0, 35.0]), (0.0, 0.0), (12.0, 30.0), (0.0, 18.0)),
        // Across Y20, where the post goes from cut to cut, and 20 mm over the plate.
        ("across the way", || wire([-35.0, 35.0]), (0.0, 0.0), (12.0, 60.0), (0.0, 40.0)),
    ]);
}

#[test]
fn a_block_under_the_work_of_a_trunnion_that_its_post_turns() {
    // The corner of the work goes round at 28.7 mm from the point where the two lines meet.
    each_asks(&[("trunnion", || trunnion(0.0, 30.0), (0.0, 0.0), (10.0, 10.0), (-25.0, -10.0))]);
}

/// Two slots at X-35 and X-25 with a clearance height of 30 mm, and a jaw at this place, up to this Z.
fn milled(change: fn(&World, &mut History), at: (f64, f64), top: f64) -> Result<String, String> {
    let (world, mut h) = document(|w| LoadMachine::builtin(w, "VMC 3-axis").expect("the machine"));
    select(&world, &mut h, "LinuxCNC");
    stock(&world, &mut h, StockShape::Box { dx: 100.0, dy: 60.0, dz: 20.0 }, -10.0);
    tool(&world, &mut h, "EM-0400-2FL");
    for (name, x) in [("A", -35.0), ("B", -25.0)] {
        slot(&world, &mut h, name, "EM-0400-2FL", [x, 0.0], (10.0, 30.0));
    }
    change(&world, &mut h);
    body(&world, &mut h, "Jaw", at, (10.0, 10.0), (-5.0, top));
    if let Ok(mark) = SetStockSourceOnly::new(&world, true) {
        h.execute(&world, mark);
    }
    made(&world, &mut h);
    posting::post_setup_unwritten(&world).map(|p| p.program).map_err(|e| e.to_string())
}

fn after_a(world: &World, h: &mut History, action: AfterOperation) {
    h.execute(world, AddProgramEntry::new(world, action, Some("A")).expect("an entry"));
}

pub(super) fn with_a_rotary(world: &World, h: &mut History) {
    let load = LoadMachine::builtin(world, "Tormach 770MX + microARC 4").expect("the machine");
    h.execute(world, load);
    h.execute(world, SetSetupWcsFromPivot::new(world, "Setup1", Some([0.0; 3])).expect("the pivot"));
    slow(world);
}

/// Under the limit of the spindle of the machine with the rotary.
pub(super) fn slow(world: &World) {
    let cutter = model::find_by_name(world, "EM-0400-2FL").expect("the tool");
    let mut def = cutter.entity_view(world).try_get::<&ToolDef>(Clone::clone).expect("its sizes");
    def.tool.rpm = 8000.0;
    cutter.entity_view(world).set(def);
}

fn with_an_option(world: &World, h: &mut History) {
    select(world, h, "Haas");
    let set = BTreeMap::from([("trunnionSetups".to_owned(), OptionValue::Str("clamp".into()))]);
    let options = PostScriptOptions { by_post: BTreeMap::from([("builtin:Haas".to_owned(), set)]) };
    h.execute(world, SetPostScriptOptions::new(world, options).expect("the option"));
}

/// The text of a shipped post, as a file of a user.
fn with_a_file(world: &World, h: &mut History) {
    let path = std::env::temp_dir().join(format!("camcraft-no-proof-{}.cps", std::process::id()));
    std::fs::write(&path, posting::builtin_post_text("LinuxCNC").expect("the post")).expect("the file");
    h.execute(world, SelectPost::new(world, PostRef::File(path.display().to_string())).expect("the post"));
}

/// The text of the made-up machine with no rotary.
fn with_no_rotary(text: &str) -> String {
    let at = |part: &str| text.find(part).expect("the part of the machine");
    let (from, to) = (at(",\n      { \"id\": \"cradle\""), at(",\n      { \"id\": \"head\""));
    format!("{}{}", &text[..from], &text[to..])
}

/// The made-up machine with no rotary. It states these sizes of its spindle too.
fn with_a_spindle(world: &World, h: &mut History, sizes: &str) {
    let wide = TRUNNION.replace("\"max_speed\": 15000.0", &format!("\"max_speed\": 15000.0{sizes}"));
    let text = with_no_rotary(&wide);
    let load = LoadMachine::new(world, "wide.mch".into(), Some(parse_mch(&text).expect("the machine"))).expect("load");
    h.execute(world, load);
}

/// A spindle with a body of 120 mm, and a holder is thinner.
fn with_a_wide_spindle(world: &World, h: &mut History) {
    with_a_spindle(world, h, ", \"body_diameter\": 120.0, \"body_length\": 300.0");
}

/// None: the post asks as it should, or it posts as it should.
fn wrong(posted: &Result<String, String>, asks: bool) -> Option<String> {
    let asked = posted.as_ref().is_err_and(|why| why.contains("'Jaw' (Setup2)") && why.contains(NO_ANSWER));
    (asked != asks || (!asks && posted.is_err())).then(|| format!("{posted:?}"))
}

/// The jaw stands 40 mm beside the stock and over the clearance height, in the way of the spindle alone.
#[test]
fn the_body_of_the_spindle_reaches_further_than_the_holder() {
    assert_eq!(wrong(&milled(|w, h| with_a_spindle(w, h, ""), (95.0, 0.0), 300.0), false), None, "the holder does not reach it");
    assert_eq!(wrong(&milled(with_a_wide_spindle, (95.0, 0.0), 300.0), true), None, "the spindle does");
    assert_eq!(wrong(&milled(with_a_wide_spindle, (120.0, 0.0), 300.0), false), None, "the spindle does not reach this one");
}

/// The jaw in the stock is 40 mm and more from each move.
#[test]
fn a_clear_milling_job_asks_for_a_near_jaw_and_not_for_a_far_one() {
    type Change = (&'static str, fn(&World, &mut History));
    let changes: [Change; 9] = [
        ("nothing", |_, _| {}),
        ("a trip home", |w, h| {
            select(w, h, "Haas");
            after_a(w, h, AfterOperation::GoHome);
        }),
        ("M0", |w, h| after_a(w, h, AfterOperation::ProgramStop)),
        ("M1", |w, h| after_a(w, h, AfterOperation::OptionalStop)),
        ("M0 on a post that goes across at its safe height", |w, h| {
            select(w, h, "Haas");
            after_a(w, h, AfterOperation::ProgramStop);
        }),
        ("M1 on that post", |w, h| {
            select(w, h, "Haas");
            after_a(w, h, AfterOperation::OptionalStop);
        }),
        ("another post of ours", |w, h| select(w, h, "Haas")),
        ("an option of that post", with_an_option),
        ("a post of a user", with_a_file),
    ];
    let mut bad = Vec::new();
    for (what, change) in changes {
        for (place, at, asks) in [("in the stock", (35.0, 0.0), true), ("far away", (3000.0, 0.0), false)] {
            bad.extend(wrong(&milled(change, at, 5.0), asks).map(|how| format!("{what}, {place}: {how}")));
        }
    }
    assert!(bad.is_empty(), "{} rows:\n{}", bad.len(), bad.join("\n"));
}

/// Something can turn the part there, or nobody can read that nothing does.
#[test]
fn a_far_jaw_asks_on_a_machine_that_can_turn_the_part() {
    let gone = |w: &World, h: &mut History| h.execute(w, LoadMachine::new(w, "gone.mch".into(), None).expect("load"));
    for change in [with_a_rotary, gone] {
        assert_eq!(wrong(&milled(change, (3000.0, 0.0), 5.0), true), None);
    }
}

/// The made-up machine with no rotary and a safe height 300 mm under its Z0, which is 800 mm under the top of
/// its travel. The Haas post goes across there.
pub(super) fn with_a_low_safe_height(world: &World, h: &mut History) {
    let text = with_no_rotary(TRUNNION).replace("\"safe_retract\": 0.0", "\"safe_retract\": -300.0");
    assert!(text.contains("-300.0"), "the machine states the low height");
    h.execute(world, LoadMachine::new(world, "low.mch".into(), Some(parse_mch(&text).expect("the machine"))).expect("load"));
    select(world, h, "Haas");
}

/// A tower up to Z60 can be in the way across at that height.
#[test]
fn a_safe_height_under_the_top_of_the_travel_is_no_proof() {
    assert_eq!(wrong(&milled(with_a_low_safe_height, (0.0, 0.0), 60.0), true), None, "the tower in the stock");
    assert_eq!(wrong(&milled(with_a_low_safe_height, (3000.0, 0.0), 60.0), false), None, "the tower far away");
}

/// Each of two setups has its own post, so they are two files and nothing stops. One script for both of them
/// writes one file, with a pause between the two. It names the same jaw, so the yes covers that program too.
#[test]
fn a_script_for_two_setups_asks_for_the_same_jaw_and_has_the_same_yes() {
    let (world, mut h) = document(|w| LoadMachine::builtin(w, "VMC 3-axis").expect("the machine"));
    select(&world, &mut h, "LinuxCNC");
    stock(&world, &mut h, StockShape::Box { dx: 100.0, dy: 60.0, dz: 20.0 }, -10.0);
    tool(&world, &mut h, "EM-0400-2FL");
    slot(&world, &mut h, "A", "EM-0400-2FL", [-35.0, 0.0], (10.0, 30.0));
    h.execute(&world, CreateSetup::new(&world, Some("Setup3"), Some("Setup1")).expect("a third setup"));
    h.execute(&world, SetSetupPost::new(&world, "Setup3", Some(PostRef::Named("Fanuc".into()))).expect("its own post"));
    h.execute(&world, ActivateSetup::new(&world, Some("Setup3")).expect("activate"));
    slot(&world, &mut h, "B", "EM-0400-2FL", [-25.0, 0.0], (10.0, 30.0));
    body(&world, &mut h, "Jaw", (35.0, 0.0), (10.0, 10.0), (-5.0, 5.0));
    for setup in ["Setup1", "Setup3"] {
        h.execute(&world, ActivateSetup::new(&world, Some(setup)).expect("activate"));
        if let Ok(mark) = SetStockSourceOnly::new(&world, true) {
            h.execute(&world, mark);
        }
    }
    made(&world, &mut h);
    let one = || {
        let out = std::env::temp_dir().join(format!("camcraft_10402_{}.nc", std::process::id()));
        let one = posting::post_script(&world, &out, posting::builtin_post_text("LinuxCNC").expect("the post")).map(|_| ());
        let _ = std::fs::remove_file(&out);
        one
    };
    let held = one();
    assert!(held.as_ref().is_err_and(|why| why.contains("where Setup3 cuts, or close to it: 'Jaw' (Setup2)")), "{held:?}");
    for setup in ["Setup1", "Setup3"] {
        super::one_question::yes(&world, &mut h, setup);
    }
    one().expect("the person said that the jaw is off in both setups");
}
