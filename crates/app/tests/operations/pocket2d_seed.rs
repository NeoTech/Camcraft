//! #8894: a new 2D Pocket for the 6 mm bull-nose `BB-0600-R1` generates, and
//! a stepover the user set is untouched: the seed reaches the new operation
//! only, and the planner's answer on a set stepover is what it was.
//!
//! The fixture is the flat plate of `pocket_stepover.rs`.
//!
//! Provenance: the issue's own repro; no vendor material.
//!
//! Gate map (#8894): covers app::operation::seed, app::operation::waterline_reach,
//! app::operation::generate (the 2D Pocket arm).

use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, SetStock};
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::machining2d::PocketStrategy;
use camcraft_app::operation::{Height, KindInfo, OpParams, OpType, SrcRef, seed_for_tool, seed_params};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::model;
use flecs_ecs::prelude::World;

fn params(how: PocketStrategy, step: Option<f64>) -> OpParams {
    let mut p = seed_params(OpType::Pocket.ordinal());
    if let OpParams::Pocket { strategy, stepover, clearance_z, retract_z, top_z, bottom_z, .. } = &mut p {
        *strategy = how;
        *retract_z = None;
        if let Some(s) = step {
            *stepover = s;
        }
        (*clearance_z, *top_z, *bottom_z) = (Height::fixed(30.0), Height::fixed(14.0), Height::fixed(10.0));
    }
    p
}

/// A job for `tool`; `seed` runs the one seed chain on the params first, as
/// every new-operation site does.
fn job(tool: &str, mut p: OpParams, seed: bool) -> (World, History) {
    let t = catalog().into_iter().find(|(n, _)| *n == tool).map(|(_, t)| t).expect("catalog");
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-20.0, -15.0, 0.0), Point3::new(20.0, 15.0, 10.0))));
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 40.0, dy: 30.0, dz: 14.0 }, Location::default()).expect("stock"));
    h.execute(&world, AddTool::new(&world, tool, t.clone()).expect("tool"));
    if seed {
        seed_for_tool(&world, &mut p, &t);
    }
    h.execute(&world, CreateOperation::new(&world, "O", tool, SrcRef::Entity("part".into()), p).expect("created; generate judges it"));
    (world, h)
}

/// The outcome of a generate: the number of moves and their length end to end,
/// mm, or the refusal text.
type Outcome<Text> = Result<(usize, f64), Text>;

fn outcome(world: &World, h: &mut History) -> Outcome<String> {
    let cmd = GenerateOperation::new(world, "O").map_err(|e| e.to_string())?;
    h.execute(world, cmd);
    let e = model::find_by_name(world, "O").expect("op");
    let path = model::toolpath_of(world, &e).expect("a path is cached");
    let ends = |m: &camcraft_app::cl::Move| (m.to.x - m.from.x).hypot(m.to.y - m.from.y).hypot(m.to.z - m.from.z);
    Ok((path.path.moves.len(), path.path.moves.iter().map(ends).sum()))
}

/// The issue's repro: a new 2D Pocket (Auto, the seeded start) with
/// `BB-0600-R1` is not refused. Unseeded it still is, with the old text.
#[test]
fn a_new_pocket2d_with_the_6_mm_bull_nose_generates() {
    let (w, mut h) = job("BB-0600-R1", params(PocketStrategy::Auto, None), true);
    let o = outcome(&w, &mut h);
    assert!(o.is_ok(), "the seeded pocket generates: {o:?}");
    let (w, mut h) = job("BB-0600-R1", params(PocketStrategy::Auto, None), false);
    let o = outcome(&w, &mut h);
    assert!(o.as_ref().is_err_and(|e| e.contains("at most 2.000 mm for the Auto strategy")), "the 3.0 mm start is still refused by name: {o:?}");
}

/// A stepover that the user set is no seed: the operation keeps it, and the
/// planner answers it as it did before #8894. Each row was read on `main` and
/// on the change, with the same moves on both: the refusal, or the number of
/// moves and their length. The length has a tolerance, so the last digit of a
/// sine on another system does not turn it red.
#[test]
fn a_set_stepover_plans_as_it_did() {
    let refusal = "stepover 3.000 mm leaves bands the tool cannot reach (at most 2.000 mm for the Auto strategy, and Auto lays the rings of Waterline at half the diameter and under: half the 4.000 mm flat at the tip of the 6.000 mm tool)";
    let cases: [(&str, PocketStrategy, f64, Outcome<&str>); 6] = [
        ("BB-0600-R1", PocketStrategy::Auto, 1.5, Ok((51, 829.719))),
        ("BB-0600-R1", PocketStrategy::Auto, 3.0, Err(refusal)),
        ("BB-0600-R1", PocketStrategy::Waterline, 2.0, Ok((38, 517.5585))),
        ("BB-0600-R1", PocketStrategy::Zigzag, 4.0, Ok((31, 489.919))),
        ("EM-0600-4FL", PocketStrategy::Auto, 3.0, Ok((35, 557.879))),
        ("EM-0600-4FL", PocketStrategy::Zigzag, 6.0, Ok((27, 421.959))),
    ];
    for (tool, how, step, want) in cases {
        // A set value is built without the seed.
        let (world, mut h) = job(tool, params(how, Some(step)), false);
        let e = model::find_by_name(&world, "O").expect("op");
        let kept = model::operation_of(&world, &e).map(|o| o.params);
        assert!(matches!(kept, Some(OpParams::Pocket { stepover, .. }) if stepover == step), "{tool} {how:?} {step}");
        match (outcome(&world, &mut h), want) {
            (Ok((n, len)), Ok((moves, length))) => assert!(n == moves && (len - length).abs() < 1e-3, "{tool} {how:?} {step}: {n} moves, {len:.4} mm"),
            (Err(e), Err(text)) => assert!(e.contains(text), "{tool} {how:?} {step}: {e}"),
            (got, _) => panic!("{tool} {how:?} {step}: {got:?}"),
        }
    }
}

/// The law, through the planner and not only `check`: for every catalog tool
/// the 2D Pocket accepts, a new seeded Auto pocket generates a path (#8894,
/// the pre-review's N1; `check` passed `EM-0200-2FL` at 3.0 mm where the
/// planner refused, so `check` alone is not the law).
#[test]
fn a_new_pocket2d_generates_for_every_catalog_tool_the_kind_accepts() {
    let kinds = KindInfo::ALL[OpType::Pocket.ordinal()].tool_kinds;
    let mut seen = 0;
    for (name, tool) in catalog() {
        if !kinds.contains(&tool.kind) {
            continue;
        }
        seen += 1;
        let (w, mut h) = job(name, params(PocketStrategy::Auto, None), true);
        let o = outcome(&w, &mut h);
        assert!(o.is_ok(), "{name}: a new seeded 2D Pocket must generate: {o:?}");
    }
    assert!(seen > 10, "the catalog holds the tools the kind takes ({seen})");
}
