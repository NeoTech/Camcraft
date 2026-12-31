//! What the older suites of the review notes need since #10170: the post asks one question about
//! a fixture of another setup, and only where a cut meets it. The reading of the cut here is our
//! own second one, so a job that posts with a cut through a fixture is a red row.
//! Provenance: a cylinder along the path against the box of the body.
use super::turn_casting::reviewed;
use super::turn_fixture_casting::program;
use super::*;
use camcraft_app::commands::ConfirmFixturesOff;
use camcraft_app::fixture_elsewhere::questions;
use camcraft_app::{fixture, setup};

/// The fixtures of each question that waits for its answer.
pub(super) fn waiting(world: &World) -> Vec<Vec<String>> {
    questions(world).into_iter().filter(|q| !q.answered).map(|q| q.fixtures.into_iter().map(|f| f.fixture).collect()).collect()
}

/// A new path, and then the names in the question of the post.
pub(super) fn asked(world: &World, h: &mut History) -> Vec<Vec<String>> {
    let end = program(world, h);
    let names = waiting(world);
    assert!(names.is_empty() || end.is_err(), "a question that waits holds the post");
    names
}

/// The slot, 8 mm long along X, with its middle at this point.
pub(super) fn slot_at(world: &World, x: f64, y: f64) {
    let e = model::find_by_name(world, "Slot").expect("the slot");
    let mut op = model::operation_of(world, &e).expect("params");
    let OpParams::Slot { a, b, .. } = &mut op.params else { panic!("expected Slot") };
    ((a.x, a.y), (b.x, b.y)) = ((x - 4.0, y), (x + 4.0, y));
    e.entity_view(world).set(op);
}

/// The slot 20 mm beside a jaw at this point, so that no cut meets the jaw. A cut that does meet it
/// asks beside the stock too (`one_question`).
pub(super) fn slot_beside(world: &World, x: f64, y: f64) {
    slot_at(world, x + 20.0, y);
}

/// The post of a new path, where the user says yes to a question that waits. The notes stay.
pub(super) fn with_a_yes(world: &World, h: &mut History) -> Result<String, String> {
    let first = program(world, h);
    let waits: Vec<String> = questions(world).into_iter().filter(|q| !q.answered).filter_map(|q| q.setup).collect();
    if waits.is_empty() {
        return first;
    }
    for name in waits {
        h.execute(world, ConfirmFixturesOff::yes(world, &name).expect("a question that waits"));
    }
    posting::post_setup_unwritten(world).map(|p| p.program).map_err(|e| e.to_string())
}

/// The user reviews each note and answers each question.
pub(super) fn settled_post(world: &World, h: &mut History) -> Result<String, String> {
    reviewed(world, h);
    with_a_yes(world, h)
}

/// The fixtures of other setups whose box the tool of the Slot goes through.
pub(super) fn met(world: &World) -> Vec<String> {
    nearer_than(world, -0.05)
}

/// The fixtures of other setups whose box is nearer to the tool of the Slot than `gap_to` in mm.
/// Below zero: that deep in the box.
fn nearer_than(world: &World, gap_to: f64) -> Vec<String> {
    let e = model::find_by_name(world, "Slot").expect("the operation");
    let op = model::operation_of(world, &e).expect("params");
    let tool = model::tool_of(world, &model::find_by_name(world, &op.tool).expect("the tool")).expect("a tool");
    let (r, path) = (tool.diameter / 2.0, model::toolpath_of(world, &e).expect("its path").path);
    let here = setup::effective(world, op.setup.as_deref());
    let points: Vec<Point3> = path
        .moves
        .windows(2)
        .flat_map(|m| {
            let (a, b) = (m[0].to, m[1].to);
            let long = (b.x - a.x).hypot(b.y - a.y).hypot(b.z - a.z);
            let steps = (long / 0.25).ceil().max(1.0);
            (0..=steps as usize).map(move |i| {
                let t = i as f64 / steps;
                Point3::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t, a.z + (b.z - a.z) * t)
            })
        })
        .collect();
    let through = |tris: &[Triangle]| {
        let corners = || tris.iter().flat_map(|t| [t.a, t.b, t.c]);
        let side = |of: fn(&Point3) -> f64| corners().fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), p| (lo.min(of(&p)), hi.max(of(&p))));
        let (x, y, z) = (side(|p| p.x), side(|p| p.y), side(|p| p.z));
        let gap = |v: f64, (lo, hi): (f64, f64)| (lo - v).max(v - hi).max(0.0);
        points.iter().any(|p| p.z < z.1 + gap_to && gap(p.x, x).hypot(gap(p.y, y)) < r + gap_to)
    };
    model::model_entities(world)
        .into_iter()
        .filter(|(_, b)| fixture::def_of(world, b).is_some_and(|d| setup::effective(world, d.setup.as_deref()) != here))
        .filter(|(_, b)| model::world_facets(world, b).is_some_and(|tris| through(&tris)))
        .map(|(name, _)| name)
        .collect()
}

/// Is the end of the post right for a fixture in the stock? A note of `by` can hold it, and the
/// question does where a cut meets the fixture, and only there: a cut along its face, with no gap,
/// meets it. Without the two, no cut may meet one. The new path must be there.
pub(super) fn right_in_the_stock(world: &World, said: &[String], end: &Result<String, String>, by: &[&str]) -> bool {
    let noted = !said.is_empty();
    let held_by_note = end.as_ref().is_err_and(|why| why.contains("Slot") && by.iter().any(|note| why.contains(note)));
    let waits = !waiting(world).is_empty();
    said.iter().all(|note| by.contains(&note.as_str()))
        && (!noted || held_by_note)
        && (!waits || (end.is_err() && !nearer_than(world, 0.05).is_empty()))
        && (noted || waits || (end.is_ok() && met(world).is_empty()))
}
