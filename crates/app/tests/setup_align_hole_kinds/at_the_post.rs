//! What the older suites of the review notes need since #10170: the post asks one question about
//! a fixture of another setup, where it stands near the work. The reading of that here is our own
//! second one, so a job that posts with a near fixture and no question is a red row.
//! Provenance: the box of the stock and of the path, as wide as the tool, against the box of the body.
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

/// A box that holds these points.
fn box_of(points: impl Iterator<Item = Point3>) -> [(f64, f64); 3] {
    points.fold([(f64::INFINITY, f64::NEG_INFINITY); 3], |b, p| {
        let p = [p.x, p.y, p.z];
        [0, 1, 2].map(|k| (b[k].0.min(p[k]), b[k].1.max(p[k])))
    })
}

/// Is a fixture of another setup nearer to the stock and to the way of the Slot than the widest part of
/// its tool, and not under both? `more`: so many mm further out.
fn near(world: &World, more: f64) -> bool {
    let e = model::find_by_name(world, "Slot").expect("the operation");
    let op = model::operation_of(world, &e).expect("params");
    let tool = model::tool_of(world, &model::find_by_name(world, &op.tool).expect("the tool")).expect("a tool");
    let wide = tool.diameter.max(tool.shank_d).max(tool.holder_d) / 2.0 + more;
    let here = setup::effective(world, op.setup.as_deref());
    let stock = camcraft_app::setup_stock::effective_stock_facets(world, op.setup.as_deref()).expect("the stock");
    let way = model::toolpath_of(world, &e).expect("its path").path;
    let corners = |tris: &[Triangle]| tris.iter().flat_map(|t| [t.a, t.b, t.c]).collect::<Vec<_>>();
    let work = box_of(corners(&stock).into_iter().chain(way.moves.iter().flat_map(|m| [m.from, m.to])));
    let meets = |tris: Vec<Triangle>| {
        let b = box_of(corners(&tris).into_iter());
        (0..2).all(|k| b[k].0 < work[k].1 + wide && b[k].1 > work[k].0 - wide) && b[2].1 > work[2].0 - more
    };
    model::model_entities(world)
        .into_iter()
        .filter(|(_, b)| fixture::def_of(world, b).is_some_and(|d| setup::effective(world, d.setup.as_deref()) != here))
        // A cut on the fixture itself is on purpose.
        .filter(|(name, _)| !matches!(&op.src, SrcRef::Entity(on) if on == name))
        .any(|(_, b)| model::world_facets(world, &b).is_some_and(|tris| meets(tris.to_vec())))
}

/// The post asks where a fixture of another setup is near, and only there. `end`: what the post did.
pub(super) fn asks_where_near(world: &World, end: &Result<String, String>) -> bool {
    // Nobody is asked about 1.5 mm: an arc goes that far out of the ends of its move.
    if waiting(world).is_empty() { end.is_err() || !near(world, -1.5) || !questions(world).is_empty() } else { end.is_err() && near(world, 1.5) }
}

/// Is the end of the post right for a fixture that came into the stock? A note of `by` holds it, or the
/// question does.
pub(super) fn right_in_the_stock(world: &World, said: &[String], end: &Result<String, String>, by: &[&str]) -> bool {
    let held_by_note = end.as_ref().is_err_and(|why| why.contains("Slot") && by.iter().any(|note| why.contains(note)));
    said.iter().all(|note| by.contains(&note.as_str()))
        && (said.is_empty() || held_by_note)
        && (!said.is_empty() || end.is_ok() || !waiting(world).is_empty())
        && asks_where_near(world, end)
}
