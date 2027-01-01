//! #10170: what the check of the fixtures believes of a program, against the posted text of EVERY mill
//! post that we ship, each with its own first approach, tool change and change of the work offset. A
//! place or a height that the text goes to and that the check did not read is red. A new post is in
//! this test with no further step: where it refuses each job, the test is red too.
//! Provenance: our own jobs, and the words of RS-274 / ISO 6983 (`posted_moves`, `posted_words`).
use super::between_cuts::{Cut, copied, cut, made, post, select, slots};
use super::posted_moves::{HOME, Step, read};
use super::posted_words::in_iso;
use super::*;
use camcraft_app::commands::{ActivateSetup, DeleteEntity, SetOperationSetup, SetSetupMachine, SetSetupWorkOffset};
use camcraft_app::drilling::Hole;
use camcraft_app::fixture_elsewhere::{Believed, believed};
use camcraft_app::geo2d::Point2;
use camcraft_app::machine::Kind;
use camcraft_app::schema::PatternOrder;
use flecs_ecs::prelude::*;

/// The posted words have three decimals, and a length that goes through an inch has less.
const SAME: f64 = 2e-3;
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

/// Is the point on one of these moves?
fn on(moves: &[[Point3; 2]], p: Point3) -> bool {
    moves.iter().any(|[a, b]| {
        let d = [b.x - a.x, b.y - a.y, b.z - a.z];
        let v = [p.x - a.x, p.y - a.y, p.z - a.z];
        let long = d.iter().map(|c| c * c).sum::<f64>();
        let k = if long > 0.0 { ((0..3).map(|i| d[i] * v[i]).sum::<f64>() / long).clamp(0.0, 1.0) } else { 0.0 };
        (0..3).all(|i| (v[i] - k * d[i]).abs() <= SAME)
    })
}

/// Did the check read this move of the section? An arc is in a path only.
fn is_read(section: &Believed, step: &Step) -> bool {
    if step.arc.is_some() {
        return true;
    }
    if step.from.is_none() {
        let lands = step.to[0].is_nan() || on(&section.moves, Point3::new(step.to[0], step.to[1], step.to[2]));
        return section.from_nowhere && step.to[2] >= section.lowest - SAME && lands;
    }
    step.points().into_iter().all(|p| on(&section.moves, p))
}

/// The first move of the text that the check did not read, or a section that the text has not.
fn not_read(steps: &[Step], sections: &[Believed], numbers: &[(String, u32)]) -> Option<String> {
    let tool_of = |s: &Believed| numbers.iter().find(|(name, _)| *name == s.tool).map_or(0, |(_, n)| *n);
    let mut at = 0;
    // Before its first tool change, and on the way to one, the program goes home only.
    for step in steps.iter().filter(|s| s.from_z < HOME || s.to[2] < HOME) {
        // The sections come in their order.
        match (at..sections.len()).take(2).find(|i| tool_of(&sections[*i]) == step.tool && is_read(&sections[*i], step)) {
            Some(i) => at = i,
            None => return Some(format!("after '{}' starts: {step:?}", sections[at].operation)),
        }
    }
    (at + 1 != sections.len()).then(|| format!("the text ends in '{}'", sections[at].operation))
}

/// A job, its text, what the check read, and the tool numbers.
type Posted = (Job, String, Vec<Believed>, Vec<(String, u32)>);

/// Each job that this post writes.
fn jobs_of(name: &str) -> Vec<Posted> {
    let posted = |what: Job| {
        let world = job(name, what);
        let text = post(&world).map_err(|why| format!("{name}, {what:?}: {why}"))?;
        Ok::<_, String>((what, in_iso(name, &text), believed(&world, HOME - 1.0), camcraft_app::tool_numbers::numbers(&world).expect("the tool numbers")))
    };
    let mut why = Vec::new();
    for jobs in [&[Job::Whole][..], &[Job::OneSetup], &[Job::Slots, Job::Holes]] {
        match jobs.iter().map(|j| posted(*j)).collect::<Result<Vec<_>, _>>() {
            Ok(all) => return all,
            Err(no) => why.push(no),
        }
    }
    panic!("no job posts, so nobody compared this post:\n{}", why.join("\n"));
}

pub(super) fn mill_posts() -> Vec<&'static str> {
    posting::BUILTINS.iter().map(|(name, _)| *name).filter(|name| posting::post_serves(name, Kind::Mill)).collect()
}

#[test]
fn the_check_reads_each_move_of_the_text_of_every_mill_post() {
    let posts = mill_posts();
    let lanes: Vec<Vec<&str>> = (0..4).map(|k| posts.iter().copied().skip(k).step_by(4).collect()).collect();
    let one = |name: &str| -> Vec<String> {
        let all = jobs_of(name);
        println!("{name}: {:?}", all.iter().map(|(what, ..)| what).collect::<Vec<_>>());
        all.iter().filter_map(|(what, text, sections, numbers)| not_read(&read(text), sections, numbers).map(|why| format!("{name}, {what:?}: {why}"))).collect()
    };
    let bad: Vec<String> = std::thread::scope(|s| {
        let lanes: Vec<_> = lanes.iter().map(|l| s.spawn(|| l.iter().flat_map(|name| one(name)).collect::<Vec<_>>())).collect();
        lanes.into_iter().flat_map(|l| l.join().expect("a lane")).collect()
    });
    println!("{} mill posts", posts.len());
    assert!(posts.len() >= 19 && bad.is_empty(), "{} posts, {} go where the check does not look:\n{}", posts.len(), bad.len(), bad.join("\n"));
}

/// The judge of this test sees a height that is not read: the text goes 1 mm lower, or beside.
#[test]
fn a_height_that_the_check_did_not_read_is_found() {
    for (what, text, sections, numbers) in jobs_of("LinuxCNC") {
        let steps = read(&text);
        assert_eq!(not_read(&steps, &sections, &numbers), None, "{what:?}");
        let across = |s: &&Step| s.from.is_some_and(|[x, y]| (x - s.to[0]).hypot(y - s.to[1]) > 10.0) && s.to[2] < HOME;
        let i = steps.iter().position(|s| across(&s)).expect("a way across");
        let mut lower = steps.clone();
        (lower[i].from_z, lower[i].to[2]) = (lower[i].from_z - 1.0, lower[i].to[2] - 1.0);
        assert!(not_read(&lower, &sections, &numbers).is_some(), "{what:?}: {:?}", lower[i]);
        let mut beside = steps;
        beside[i].to[1] += 1.0;
        assert!(not_read(&beside, &sections, &numbers).is_some(), "{what:?}: {:?}", beside[i]);
    }
}
