//! #10170: the post writes moves that are in no path of an operation: from a cut to the next one,
//! from a pattern copy to the next one, to a tool change and back. A fixture of another setup in the
//! way of such a move asks too. The rows are those of the two reviews of the pull request; the
//! judge of each row reads the posted program (`posted_moves`).
//! Provenance: the tables of the reviews, over the job of `turn_fixture_casting`.
use super::at_the_post::waiting;
use super::one_question::yes;
use super::posted_moves::strikes;
use super::turn_fixture_casting::casting;
use super::version_places_stock::block;
use super::*;
use camcraft_app::commands::{CreatePatternFolder, ImportFixture, SelectPost};
use camcraft_app::fixture_elsewhere::NO_ANSWER;
use camcraft_app::schema::{PatternKind, PatternOrder, PostRef};

/// A slot along Y with its middle at (x, 0), and the clearance height of its operation.
pub(super) struct Cut {
    pub x: f64,
    pub clear: f64,
    pub tool: &'static str,
}

const SMALL: &str = "EM-0400-2FL";
const LARGE: &str = "EM-1000-4FL";

pub(super) fn cut(x: f64, clear: f64) -> Cut {
    Cut { x, clear, tool: SMALL }
}

/// The casting (its top is at Z10) with these slots in this order, each 4 mm deep.
pub(super) fn slots(cuts: &[Cut]) -> (World, History) {
    let (world, mut h) = casting();
    for (i, c) in cuts.iter().enumerate() {
        if model::find_by_name(&world, c.tool).is_none() {
            let tool = catalog().into_iter().find(|(n, _)| *n == c.tool).map(|(_, t)| t).expect("the tool");
            h.execute(&world, AddTool::new(&world, c.tool, tool).expect("add the tool"));
        }
        let first = model::find_by_name(&world, "Slot").expect("the slot");
        let mut op = model::operation_of(&world, &first).expect("params");
        let OpParams::Slot { a, b, width, clearance_z, retract_z, bottom_z, .. } = &mut op.params else { panic!("expected Slot") };
        ((a.x, a.y), (b.x, b.y)) = ((c.x, -8.0), (c.x, 8.0));
        (*width, *bottom_z) = (if c.tool == LARGE { 12.0 } else { 6.0 }, Height::fixed(6.0));
        (*clearance_z, *retract_z) = (Height::fixed(c.clear), Some(Height::fixed(c.clear.min(12.0))));
        if i == 0 {
            op.tool = c.tool.into();
            first.entity_view(&world).set(op);
        } else {
            h.execute(&world, CreateOperation::new(&world, &format!("Slot {}", i + 1), c.tool, SrcRef::Stock, op.params).expect("a slot"));
        }
    }
    (world, h)
}

/// A box of Setup2: its middle in X and Y, its size, and its lowest and highest Z.
pub(super) fn body(world: &World, h: &mut History, name: &str, (x, y): (f64, f64), (dx, dy): (f64, f64), (lo, hi): (f64, f64)) {
    let tris = moved(block(dx, dy, hi - lo), Point3::new(x, y, f64::midpoint(lo, hi)), [0.0, 0.0, 0.0, 1.0]);
    let import = ImportModel::from_mesh(name, Mesh::from_facets(tris));
    h.execute(world, ImportFixture::new(world, import, Some("Setup2")).expect("the fixture"));
}

pub(super) fn copied(world: &World, h: &mut History, members: &[&str], spacing: f64, order: PatternOrder) {
    let kind = PatternKind::Linear { dir: [1.0, 0.0, 0.0], count: 2, spacing };
    let members: Vec<String> = members.iter().map(|m| (*m).to_owned()).collect();
    h.execute(world, CreatePatternFolder::new(world, &kind, order, &members).expect("the folder"));
}

/// New paths, and each note is answered.
pub(super) fn made(world: &World, h: &mut History) {
    for (name, _) in camcraft_app::setup::operation_order(world) {
        if !super::version_places::own_notes(world, &name).is_empty() {
            h.execute(world, camcraft_app::commands::MarkOperationReviewed::new(world, &name).expect("review"));
        }
        h.execute(world, GenerateOperation::new(world, &name).expect("the path"));
    }
}

pub(super) fn post(world: &World) -> Result<String, String> {
    posting::post_setup_unwritten(world).map(|p| p.program).map_err(|e| e.to_string())
}

pub(super) fn select(world: &World, h: &mut History, name: &str) {
    if let Ok(pick) = SelectPost::new(world, PostRef::Named(name.into())) {
        h.execute(world, pick);
    }
}

/// The posts of the rows. Haas goes to the next operation at the safe Z of the machine, and each
/// other one at the clearance height. All of them go to the next copy at the clearance height.
const POSTS: [&str; 4] = ["Fanuc", "Haas", "LinuxCNC", "Mach4"];

/// The two jaws of the reviews: through the top of the stock, and on it.
const IN_IT: (f64, f64) = (0.0, 50.0);
const ON_IT: (f64, f64) = (10.0, 50.0);
/// Under the clearance height, and beside each cut.
const LOW: (f64, f64) = (0.0, 30.0);

type Layout = fn() -> (World, History);

fn two(tool: &'static str) -> (World, History) {
    slots(&[cut(-35.0, 35.0), Cut { tool, ..cut(35.0, 35.0) }])
}

fn folder(order: PatternOrder, xs: &[f64], members: &[&str]) -> (World, History) {
    let cuts: Vec<Cut> = xs.iter().map(|x| cut(*x, 35.0)).collect();
    let (world, mut h) = slots(&cuts);
    copied(&world, &mut h, members, 70.0, order);
    (world, h)
}

/// The jaw is at X0 in the stock, and each cut is 20 mm or more beside it: the post always asks. With the
/// flag, one path has the way over the jaw.
const LAYOUTS: [(&str, bool, Layout); 5] = [
    ("a slot and its copy, by tool", true, || folder(PatternOrder::ByTool, &[-35.0], &["Slot"])),
    ("a slot and its copy, by part", false, || folder(PatternOrder::ByPart, &[-35.0], &["Slot"])),
    ("two slots and their copies, by part", false, || folder(PatternOrder::ByPart, &[-35.0, -25.0], &["Slot", "Slot 2"])),
    ("two slots", false, || two(SMALL)),
    ("two slots with two tools", false, || two(LARGE)),
];

/// Does the post ask, and does the program go through the jaw? The judge reads the program that the
/// post gives after the yes.
fn read(world: &World, h: &mut History) -> Result<(bool, Option<bool>), String> {
    made(world, h);
    let waits = !waiting(world).is_empty();
    let first = post(world);
    if waits != first.is_err() {
        return Err(format!("a question waits={waits}, and the post: {first:?}"));
    }
    if waits {
        yes(world, h, "Setup1");
    }
    Ok((waits, strikes(world, &post(world)?)))
}

#[test]
fn a_jaw_between_two_cuts_asks_also_when_the_program_misses_it() {
    let mut bad = Vec::new();
    for name in POSTS {
        for (what, in_one_path, layout) in LAYOUTS {
            for (lo, hi) in [IN_IT, ON_IT, LOW] {
                let (world, mut h) = layout();
                body(&world, &mut h, "Jaw", (0.0, 0.0), (12.0, 40.0), (lo, hi));
                select(&world, &mut h, name);
                let through = hi > 35.0 && (in_one_path || name != "Haas");
                let got = read(&world, &mut h);
                if got != Ok((true, Some(through))) {
                    bad.push(format!("{name}, {what}, jaw Z{lo} to Z{hi}: must ask, and go through={through}: {got:?}"));
                }
            }
        }
    }
    assert!(bad.is_empty(), "{} rows:\n{}", bad.len(), bad.join("\n"));
}

/// Only the copy of the second slot cuts where the jaw stands.
#[test]
fn a_jaw_in_the_second_part_of_a_folder_asks() {
    for order in [PatternOrder::ByTool, PatternOrder::ByPart] {
        let (world, mut h) = folder(order, &[-35.0, -25.0], &["Slot", "Slot 2"]);
        body(&world, &mut h, "Jaw", (45.0, 0.0), (4.0, 10.0), (0.0, 9.0));
        assert_eq!(read(&world, &mut h), Ok((true, Some(true))), "{order:?}");
    }
}

/// A larger tool comes down over the end of the last cut, X-36 Y-8, before it goes to its own cut.
/// The box is 4 mm beside that point: beside the flutes and the shank of the small tool. It stands over
/// the stock and over the height of the first rapid of the program, so the post asks for both.
#[test]
fn the_way_down_of_the_next_tool_over_the_last_cut_counts() {
    for (tool, through) in [(LARGE, true), (SMALL, false)] {
        let (world, mut h) = slots(&[cut(-35.0, 35.0), Cut { tool, ..cut(35.0, 35.0) }]);
        body(&world, &mut h, "Jaw", (-45.0, -8.0), (10.0, 4.0), (36.0, 37.0));
        select(&world, &mut h, "Fanuc");
        assert_eq!(read(&world, &mut h), Ok((true, Some(through))), "{tool}");
    }
}

/// The jaw stands in a cut, and the person says that it is off. Then the program goes from cut to cut on
/// another way or at another height: the jaw is off there too.
#[test]
fn a_yes_holds_for_another_order_another_height_and_another_post() {
    type Step = fn(&World, &mut History);
    let steps: [(&str, Step); 3] = [
        ("the order", |w, h| h.execute(w, camcraft_app::commands::ReorderOperation::new(w, "Slot 3", "Slot", false).expect("the new order"))),
        ("the clearance height", |w, _| {
            let e = model::find_by_name(w, "Slot 2").expect("the slot");
            let mut op = model::operation_of(w, &e).expect("params");
            let OpParams::Slot { clearance_z, .. } = &mut op.params else { panic!("expected Slot") };
            *clearance_z = Height::fixed(30.0);
            e.entity_view(w).set(op);
        }),
        ("the post", |w, h| select(w, h, "Haas")),
    ];
    for (what, step) in steps {
        let (world, mut h) = slots(&[cut(-35.0, 35.0), cut(0.0, 35.0), cut(35.0, 35.0)]);
        body(&world, &mut h, "Jaw", (0.0, 0.0), (12.0, 40.0), IN_IT);
        select(&world, &mut h, "Fanuc");
        made(&world, &mut h);
        yes(&world, &mut h, "Setup1");
        made(&world, &mut h);
        post(&world).unwrap_or_else(|why| panic!("{what}: posts after the yes: {why}"));
        step(&world, &mut h);
        made(&world, &mut h);
        assert!(waiting(&world).is_empty(), "{what}");
        post(&world).unwrap_or_else(|why| panic!("{what}: posts after the change: {why}"));
    }
}

/// The first rapid of a program comes from a place that no document has. A jaw in the stock asks at each
/// height. One that stands far out is named in the report when it is over the height of that rapid.
#[test]
fn the_first_rapid_of_a_program_names_a_tall_jaw_far_out() {
    let job = |x: f64, hi: f64, name: &str| {
        let (world, mut h) = slots(&[cut(-35.0, 35.0)]);
        body(&world, &mut h, "Jaw", (x, 0.0), (12.0, 40.0), (0.0, hi));
        select(&world, &mut h, name);
        made(&world, &mut h);
        let named = posting::verification_report(&world).not_judged.unwrap_or_default();
        (waiting(&world).len(), post(&world).is_ok(), named.contains("'Jaw' (Setup2)") && named.contains("first rapid"))
    };
    // Haas goes across at the safe height that the machine states. It can be under the top of the travel.
    for name in ["Fanuc", "LinuxCNC", "Mach4", "Haas"] {
        assert_eq!(job(0.0, 50.0, name), (1, false, false), "{name}: in the stock");
        assert_eq!(job(300.0, 50.0, name), (0, true, true), "{name}: far and tall");
        assert_eq!(job(0.0, 30.0, name), (1, false, false), "{name}: low, in the stock");
        assert_eq!(job(300.0, 30.0, name), (0, true, false), "{name}: far and low");
    }
}

/// A script that is given at the post goes another way than the mounted Haas post. It names the same jaw, so it
/// is held before the yes, and the yes covers it.
#[test]
fn a_script_that_goes_another_way_has_the_same_question_and_the_same_yes() {
    let (world, mut h) = two(SMALL);
    body(&world, &mut h, "Jaw", (0.0, 0.0), (12.0, 40.0), IN_IT);
    select(&world, &mut h, "Haas");
    made(&world, &mut h);
    let out = std::env::temp_dir().join(format!("camcraft_10170_{}.nc", std::process::id()));
    let through = |name: &str| posting::post_script(&world, &out, posting::builtin_post_text(name).expect("a shipped post")).map(|_| ());
    for name in ["Fanuc", "Haas"] {
        assert!(through(name).is_err_and(|why| why.contains("'Jaw' (Setup2)") && why.contains(NO_ANSWER)), "{name}");
    }
    yes(&world, &mut h, "Setup1");
    post(&world).expect("the mounted post has its yes");
    let after = [through("Fanuc"), through("Haas")];
    let _ = std::fs::remove_file(&out);
    assert_eq!(after, [Ok(()), Ok(())]);
}
