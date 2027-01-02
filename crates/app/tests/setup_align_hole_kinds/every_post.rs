//! #10170: the posted text of EVERY mill post that we ship, each with its own first approach, tool
//! change, stop and change of the work offset. A fixture of another setup at a place that the text goes to
//! asks, for each such place, and so does one in the stock that no move meets. A new post is in this test
//! with no further step: where it refuses each job, the test is red too.
//! Provenance: our own jobs, and the words of RS-274 / ISO 6983 (`posted_moves`, `posted_words`).
use super::between_cuts::{Cut, copied, cut, made, post, select, slots};
use super::posted_moves::{HOME, read};
use super::posted_words::in_iso;
use super::version_places_stock::block;
use super::*;
use camcraft_app::commands::{ActivateSetup, CreateSetup, DeleteEntity, ImportFixture, SetOperationSetup, SetSetupMachine, SetSetupWorkOffset};
use camcraft_app::drilling::Hole;
use camcraft_app::fixture_elsewhere::questions;
use camcraft_app::geo2d::Point2;
use camcraft_app::machine::Kind;
use camcraft_app::schema::PatternOrder;
use flecs_ecs::prelude::*;

const LARGE: &str = "EM-1000-4FL";

/// Two holes, with the clearance height and the R plane of the operation.
pub(super) fn drill(world: &World, h: &mut History, name: &str, holes: [[f64; 2]; 2], (clear, r): (f64, f64)) {
    let mut p = retype_params(&contour_params(), OpType::Drill as usize);
    let OpParams::Drill { holes: at, clearance_z, top_z, bottom_z, retract_z, .. } = &mut p else { panic!("expected Drill") };
    (*clearance_z, *top_z, *bottom_z, *retract_z) = (Height::fixed(clear), Height::fixed(r), Some(Height::fixed(6.0)), None);
    *at = holes.iter().map(|[x, y]| Hole { xy: Point2::new(*x, *y), radius: 2.0, entry_z: 10.0, floor_z: 6.0, through: false, stepped: false }).collect();
    if model::find_by_name(world, "DR-0400").is_none() {
        let tool = catalog().into_iter().find(|(n, _)| *n == "DR-0400").map(|(_, t)| t).expect("the tool");
        h.execute(world, AddTool::new(world, "DR-0400", tool).expect("add the tool"));
    }
    h.execute(world, CreateOperation::new(world, name, "DR-0400", SrcRef::Stock, p).expect("holes"));
}

/// A post can refuse a change of the work offset, or of the tool, inside one program.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Job {
    /// Two setups with two work offsets, three tools, and a slot with a copy by tool: that section ends
    /// under its clearance height.
    Whole,
    /// Three tools.
    OneSetup,
    /// Slots at three clearance heights with one tool.
    Slots,
    /// Holes with the R plane over and under the clearance height, with one tool.
    Holes,
}

/// The clearance heights go up and down from cut to cut, with the same tool and with a new one.
fn job(name: &str, what: Job) -> World {
    let mut cuts = vec![cut(-35.0, 70.0), cut(-5.0, 30.0), cut(20.0, 45.0)];
    if matches!(what, Job::Whole | Job::OneSetup) {
        cuts.extend([Cut { tool: LARGE, ..cut(35.0, 35.0) }, Cut { tool: LARGE, ..cut(-15.0, 60.0) }]);
    }
    let (world, mut h) = slots(&cuts);
    if what != Job::Slots {
        drill(&world, &mut h, "High R", [[-20.0, 14.0], [10.0, 14.0]], (20.0, 35.0));
        drill(&world, &mut h, "Low R", [[-25.0, 14.0], [5.0, 14.0]], (40.0, 12.0));
    }
    let at = Location { pos: Point3::new(0.0, 0.0, -10.0), ..Default::default() };
    for setup in ["Setup2", "Setup1"] {
        h.execute(&world, ActivateSetup::new(&world, Some(setup)).expect("activate"));
        h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 100.0, dy: 60.0, dz: 20.0 }, at).expect("the box"));
    }
    h.execute(&world, DeleteEntity::new(&world, "blank").expect("no casting"));
    if what == Job::Holes {
        for i in ["Slot", "Slot 2", "Slot 3"] {
            h.execute(&world, DeleteEntity::new(&world, i).expect("no slot"));
        }
    }
    if what == Job::Whole {
        copied(&world, &mut h, &["Slot 2"], 12.0, PatternOrder::ByTool);
        h.execute(&world, SetSetupWorkOffset::new(&world, "Setup2", Some(1)).expect("the work offset"));
        let first = model::find_by_name(&world, "Slot 3").expect("the slot");
        let op = model::operation_of(&world, &first).expect("params");
        h.execute(&world, CreateOperation::new(&world, "Slot 9", "EM-0400-2FL", SrcRef::Stock, op.params).expect("a slot"));
        h.execute(&world, SetOperationSetup::new(&world, "Slot 9", Some("Setup2")).expect("the setup"));
    }
    // The jaw belongs to a setup that cuts nothing.
    h.execute(&world, CreateSetup::new(&world, Some("Setup3"), None).expect("a setup for the jaw"));
    h.execute(&world, ActivateSetup::new(&world, Some("Setup1")).expect("activate"));
    mount(&world, &mut h, name);
    made(&world, &mut h);
    world
}

/// The post, and the machine that it needs: the Klartext post takes one that states its control.
pub(super) fn mount(world: &World, h: &mut History, name: &str) {
    if name == "Heidenhain Klartext" {
        for setup in camcraft_app::setup::names(world) {
            h.execute(world, SetSetupMachine::builtin(world, &setup, "Fehlmann Picomax 55 (iTNC 530)").expect("the machine"));
        }
        for (_, e) in model::named_entities(world) {
            if let Some(mut def) = e.entity_view(world).try_get::<&camcraft_app::schema::ToolDef>(Clone::clone) {
                def.tool.rpm = def.tool.rpm.min(8000.0);
                e.entity_view(world).set(def);
            }
        }
    }
    select(world, h, name);
}

/// The jobs of this post, each with its text.
fn jobs_of(name: &str) -> Vec<(Job, World, String)> {
    let posted = |what: Job| {
        let world = job(name, what);
        let text = post(&world).map_err(|why| format!("{name}, {what:?}: {why}"))?;
        Ok::<_, String>((what, world, in_iso(name, &text)))
    };
    let mut why = Vec::new();
    for jobs in [&[Job::Whole][..], &[Job::OneSetup], &[Job::Slots, Job::Holes]] {
        match jobs.iter().map(|j| posted(*j)).collect::<Result<Vec<_>, _>>() {
            Ok(all) => return all,
            Err(no) => why.push(no),
        }
    }
    panic!("no job posts, so nobody read this post:\n{}", why.join("\n"));
}

/// Does the program ask for a jaw of 2 mm about this point, from Z `lo` to Z `hi`?
fn asks(world: &World, [x, y]: [f64; 2], (lo, hi): (f64, f64)) -> bool {
    let mut h = History::default();
    let solid = moved(block(2.0, 2.0, hi - lo), Point3::new(x, y, f64::midpoint(lo, hi)), [0.0, 0.0, 0.0, 1.0]);
    h.execute(world, ImportFixture::new(world, ImportModel::from_mesh("Jaw", Mesh::from_facets(solid)), Some("Setup3")).expect("the jaw"));
    let asked = questions(world).iter().any(|q| !q.answered && q.fixtures.iter().any(|f| f.fixture == "Jaw"));
    h.execute(world, DeleteEntity::new(world, "Jaw").expect("no jaw"));
    asked
}

/// What is wrong with one job of this post.
fn not_asked(what: Job, world: &World, text: &str) -> Vec<String> {
    let mut bad = Vec::new();
    let mut places: Vec<[f64; 3]> = read(text).iter().map(|s| s.to).filter(|p| p[2] < HOME && p.iter().all(|v| v.is_finite())).collect();
    places.sort_by(|a, b| a.partial_cmp(b).expect("numbers"));
    places.dedup();
    assert!(places.len() > 5, "{what:?}: the text has moves");
    // The corners of the box round all places: a straight way between two of them can cross each one.
    let end = |k: usize, least: bool| places.iter().map(|p| p[k]).reduce(if least { f64::min } else { f64::max }).expect("a place");
    let corners = (0..8).map(|c| [end(0, c & 1 == 0), end(1, c & 2 == 0), end(2, c & 4 == 0)]);
    // A jaw under the tip, and one that the shank or the holder meets.
    for [x, y, z] in places.iter().step_by((places.len() / 12).max(1)).copied().chain(corners) {
        for heights in [(z - 2.0, z + 1.0), (z + 60.0, z + 62.0)] {
            if !asks(world, [x, y], heights) {
                bad.push(format!("a jaw at X{x} Y{y} from Z{} to Z{}", heights.0, heights.1));
            }
        }
    }
    // In the stock and in no cut, and further from it than each tool reaches.
    if !asks(world, [45.0, -25.0], (-5.0, 5.0)) {
        bad.push("a jaw in the stock beside each cut".into());
    }
    if asks(world, [3000.0, 0.0], (-5.0, 5.0)) {
        bad.push("a jaw 3 m from the work asks".into());
    }
    bad.into_iter().map(|b| format!("{what:?}: {b}")).collect()
}

pub(super) fn mill_posts() -> Vec<&'static str> {
    posting::BUILTINS.iter().map(|(name, _)| *name).filter(|name| posting::post_serves(name, Kind::Mill)).collect()
}

#[test]
fn a_fixture_where_the_text_of_any_mill_post_goes_asks() {
    let posts = mill_posts();
    let lanes: Vec<Vec<&str>> = (0..4).map(|k| posts.iter().copied().skip(k).step_by(4).collect()).collect();
    let one = |name: &str| -> Vec<String> {
        let all = jobs_of(name);
        println!("{name}: {:?}", all.iter().map(|(what, ..)| what).collect::<Vec<_>>());
        all.iter().flat_map(|(what, world, text)| not_asked(*what, world, text)).map(|why| format!("{name}, {why}")).collect()
    };
    let bad: Vec<String> = std::thread::scope(|s| {
        let lanes: Vec<_> = lanes.iter().map(|l| s.spawn(|| l.iter().flat_map(|name| one(name)).collect::<Vec<_>>())).collect();
        lanes.into_iter().flat_map(|l| l.join().expect("a lane")).collect()
    });
    println!("{} mill posts", posts.len());
    assert!(posts.len() >= 19 && bad.is_empty(), "{} posts, {} rows:\n{}", posts.len(), bad.len(), bad.join("\n"));
}
