//! #10273: a skin left by a slot in a setup turned a fraction of a degree about
//! Z is metal in the next setup. The drill's hop through it is `RapidInStock`
//! and the post is refused. The same hop posts when the slot runs past both sides.
//! Provenance: the issue's job. No vendor material.

use crate::cl::MoveKind;
use crate::commands::{
    ActivateSetup, AddTool, AlignPartToSetup, CreateOperation, CreateSetup, GenerateOperation, History, ImportModel, SetStock,
};
use crate::drilling::{CycleChoice, Hole};
use crate::geo2d::Point2;
use crate::geometry::{cube, Point3};
use crate::model;
use crate::operation::{Height, OpParams, OpType, SrcRef, seed_params};
use crate::posting;
use crate::stock::StockShape;
use crate::verify::Warning;
use flecs_ecs::prelude::World;

fn tool(name: &str) -> crate::tools::Tool {
    crate::tools::catalog().into_iter().find(|(n, _)| *n == name).map(|(_, t)| t).expect(name)
}

/// Slot parallel to Y, from `left` to `right` in X. Z20 down to Z10.
/// A skin job is 80 mm wide and stops `skin` short of X=40. A clear job
/// runs past both faces of the blank.
fn slot(left: f64, right: f64) -> OpParams {
    let mut p = seed_params(OpType::Slot.ordinal());
    let OpParams::Slot { a, b, width, top_z, bottom_z, stepdown, stepover, clearance_z, .. } = &mut p else { panic!("a slot") };
    let x = (left + right) * 0.5;
    (*a, *b, *width) = (Point2::new(x, -50.0), Point2::new(x, 50.0), right - left);
    (*top_z, *bottom_z, *stepdown, *stepover) = (Height::fixed(20.0), Height::fixed(10.0), 5.0, 6.0);
    *clearance_z = Height::fixed(30.0);
    p
}

/// Hops at Z15 from X-60 to X60 at each Y. The holes sit outside the blank.
fn drill() -> OpParams {
    let mut p = seed_params(OpType::Drill.ordinal());
    let OpParams::Drill { clearance_z, retract_z, top_z, holes, cycle, peck, .. } = &mut p else { panic!("a drill") };
    // The generator hops at max(retract, R). Both at 15 so the traverse
    // crosses the blank through the skin, not along the top face.
    (*clearance_z, *retract_z, *top_z) = (Height::fixed(30.0), Some(Height::fixed(15.0)), Height::fixed(15.0));
    (*cycle, *peck) = (CycleChoice::Peck, 5.0);
    *holes = [-20.0, 0.0, 20.0]
        .into_iter()
        .flat_map(|y| [-60.0, 60.0].map(|x| Hole { xy: Point2::new(x, y), radius: 3.0, entry_z: 14.0, floor_z: 10.0, through: false, stepped: false }))
        .collect();
    p
}

/// Setup1 is the blank. Setup2 is turned 0.02° about Z and cuts the slot.
/// Setup3 is turned `more` degrees further and hops the drill across.
fn job(left: f64, right: f64, more: f64) -> World {
    let w = crate::world::new_world();
    let mut h = History::default();
    h.execute(&w, AddTool::new(&w, "EM-1200-2FL", tool("EM-1200-2FL")).expect("mill"));
    h.execute(&w, AddTool::new(&w, "DR-0600", tool("DR-0600")).expect("drill"));
    h.execute(&w, ImportModel::from_mesh("part", cube(Point3::new(-5.0, -5.0, 0.0), Point3::new(5.0, 5.0, 5.0))));
    h.execute(&w, CreateSetup::new(&w, Some("Setup1"), None).expect("Setup1"));
    h.execute(&w, SetStock::new(&w, StockShape::Box { dx: 80.0, dy: 80.0, dz: 20.0 }, Default::default()).expect("stock"));
    h.execute(&w, CreateSetup::new(&w, Some("Setup2"), Some("Setup1")).expect("Setup2"));
    h.execute(&w, AlignPartToSetup::angles(&w, "Setup2", [0.0, 0.0, 0.02]).expect("turn"));
    h.execute(&w, ActivateSetup::new(&w, Some("Setup2")).expect("Setup2 on"));
    h.execute(&w, CreateOperation::new(&w, "Slot", "EM-1200-2FL", SrcRef::Stock, slot(left, right)).expect("slot"));
    h.execute(&w, GenerateOperation::new(&w, "Slot").expect("slot path"));
    h.execute(&w, CreateSetup::new(&w, Some("Setup3"), Some("Setup2")).expect("Setup3"));
    h.execute(&w, AlignPartToSetup::angles(&w, "Setup3", [0.0, 0.0, 0.02 + more]).expect("turn more"));
    h.execute(&w, ActivateSetup::new(&w, Some("Setup3")).expect("Setup3 on"));
    h.execute(&w, CreateOperation::new(&w, "Drill", "DR-0600", SrcRef::Stock, drill()).expect("drill"));
    h.execute(&w, GenerateOperation::new(&w, "Drill").expect("drill path"));
    w
}

fn drill_warns(w: &World) -> Vec<Warning> {
    let e = model::find_by_name(w, "Drill").expect("drill");
    model::toolpath_of(w, &e).expect("path").warnings.clone()
}

fn hop_note(w: &World) -> String {
    let e = model::find_by_name(w, "Drill").expect("drill");
    let tp = model::toolpath_of(w, &e).expect("path");
    let rapids: Vec<String> = tp
        .path
        .moves
        .iter()
        .filter(|m| m.kind == MoveKind::Rapid && (m.from.z - m.to.z).abs() < 1e-6 && (m.from.x - m.to.x).abs() > 1.0)
        .map(|m| format!("{:.1},{:.1} z{:.1}", m.from.x, m.to.x, m.from.z))
        .collect();
    format!("hops={rapids:?}")
}

/// 0.1 mm is held on this main (the issue's table). The harness is wrong if this hop is not in stock.
#[test]
fn a_tenth_of_a_millimetre_skin_is_named() {
    let w = job(39.9 - 80.0, 39.9, 0.06);
    let warns = drill_warns(&w);
    let hops = warns.iter().filter(|w| matches!(w, Warning::RapidInStock { .. })).count();
    assert!(hops >= 3, "0.1 mm: {hops} rapids in stock, {warns:?}; {}", hop_note(&w));
}

/// 0.02 mm and 0.04 mm, each extra turn: every hop is in stock, and the post is refused.
#[test]
fn a_thin_skin_after_a_small_turn_refuses_the_hop() {
    for (skin, right) in [(0.02, 39.98), (0.04, 39.96)] {
        for more in [-0.02, 0.06, 0.3] {
            let w = job(right - 80.0, right, more);
            let warns = drill_warns(&w);
            let hops = warns.iter().filter(|w| matches!(w, Warning::RapidInStock { .. })).count();
            assert!(hops >= 3, "skin {skin} mm, {more}° more: {hops} rapids in stock, {warns:?}");
            let err = posting::post_setup_unwritten(&w).map(|_| ()).expect_err("the hop must not post");
            let why = err.to_string();
            assert!(why.contains("post blocked") || why.contains("rapid"), "skin {skin} mm, {more}°: {why}");
        }
    }
}

/// The slot runs 2 mm past both faces. Nothing of the blank stands at Z15, so the hop posts.
#[test]
fn a_slot_past_both_sides_posts() {
    let w = job(-42.0, 42.0, 0.06);
    let warns = drill_warns(&w);
    assert!(warns.iter().all(|w| !matches!(w, Warning::RapidInStock { .. })), "{warns:?}");
    posting::post_setup_unwritten(&w).expect("a slot past both sides posts");
}
