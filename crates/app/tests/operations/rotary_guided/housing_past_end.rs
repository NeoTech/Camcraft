//! #8079 (the round 4 pre-review's blocker): a tangent lead is judged
//! with the spindle housing the post gate sweeps. On the twisted
//! hexagonal bar (d12.4 stock flush, the BN-0600 ball, X -16..16) on a
//! copy of the Tormach 770MX + microARC 4 that states its spindle body
//! (80 mm across, 60 mm long), clearance Z130, a fixed block X 56.7..300,
//! Y -200..200, Z 60..105 stands 40.7 mm past the high end: beyond half
//! the hop plus the tool's widest radius, but within the housing's reach.
//! Before, the 1 mm tangent arc and line were written past that end, the
//! housing struck the block (129 / 53 problems) and the post gate refused
//! the whole op where lead-off posts; now each lead that would strike is
//! refused by name, and the op posts. On the machine
//! with no stated body the gate sweeps no housing, the block stands out
//! of the tool's reach, and the leads run past the free end.
//!
//! Provenance: our own fixtures over our own commands and machine files.

use camcraft_app::commands::{GenerateOperation, History, ImportModel, LoadMachine, SelectPost, SetFixtureFixed, TagFixture};
use camcraft_app::geometry::{Mesh, Point3, Triangle};
use camcraft_app::model;
use camcraft_app::multiaxis::RotaryLead;
use camcraft_app::operation::{Height, OpParams};
use camcraft_app::posting;
use camcraft_app::schema::PostRef;

use super::MICROARC;
use crate::common::twisted_bar::{self, guided, hand_change};

/// The bar's high end, mm along X.
const END: f64 = 16.0;
/// The note's words for a lead held beside workholding.
const STEEL: &str = "by the post gate's own check";

fn with_lead(lead: RotaryLead) -> OpParams {
    let mut p = guided(0.0, None);
    if let OpParams::RotaryGuided { pass_lead, clearance_z, .. } = &mut p {
        (*pass_lead, *clearance_z) = (lead, Height::fixed(130.0));
    }
    p
}

fn cube(lo: Point3, hi: Point3) -> Vec<Triangle> {
    let c = |i: u8| Point3::new(if i & 1 == 0 { lo.x } else { hi.x }, if i & 2 == 0 { lo.y } else { hi.y }, if i & 4 == 0 { lo.z } else { hi.z });
    let q = |a: u8, b: u8, cc: u8, d: u8| [Triangle::new(c(a), c(b), c(cc)), Triangle::new(c(a), c(cc), c(d))];
    [q(0, 2, 3, 1), q(4, 5, 7, 6), q(0, 1, 5, 4), q(2, 6, 7, 3), q(0, 4, 6, 2), q(1, 3, 7, 5)].concat()
}

/// The shipped microARC machine, stating its spindle body when `body`.
fn machine(world: &flecs_ecs::prelude::World, h: &mut History, body: bool) {
    if !body {
        h.execute(world, LoadMachine::builtin(world, MICROARC).expect("machine"));
        return;
    }
    let text = posting::builtin_machine_text(MICROARC).expect("the shipped machine");
    let stated = text
        .replacen("\"rigid_tapping\": true", "\"rigid_tapping\": true, \"body_diameter\": 3.1496, \"body_length\": 2.3622", 1)
        .replacen("\"model\": \"Tormach 770MX + microARC 4\"", "\"model\": \"Tormach 770MX + microARC 4 (spindle body)\"", 1);
    assert_ne!(stated, text, "the spindle body is stated");
    let m = camcraft_app::machine::parse_mch(&stated).expect("the machine with its body parses");
    h.execute(world, LoadMachine::new(world, "microarc-spindle-body.mch".into(), Some(m)).expect("machine"));
}

/// The program's notes, the most X any move reaches, the fixture
/// problems the post gate reads, and whether the setup posts.
fn run(lead: RotaryLead, body: bool) -> (Vec<String>, f64, usize, Result<(), String>) {
    let world = twisted_bar::world(0, hand_change, with_lead(lead), |w, h| machine(w, h, body));
    twisted_bar::state_pivot(&world);
    let mut h = History::default();
    h.execute(&world, SelectPost::new(&world, PostRef::Named("Tormach PathPilot".into())).expect("post"));
    h.execute(&world, ImportModel::from_mesh("block", Mesh::from_facets(cube(Point3::new(56.7, -200.0, 60.0), Point3::new(300.0, 200.0, 105.0)))));
    h.execute(&world, TagFixture::new(&world, "block", None).expect("tag the block"));
    h.execute(&world, SetFixtureFixed::new(&world, "block", true).expect("the block stands still"));
    h.execute(&world, GenerateOperation::new(&world, "OP").expect("generate"));
    let e = model::find_by_name(&world, "OP").expect("op");
    let path = model::toolpath_of(&world, &e).expect("generated").path;
    let high = path.moves.iter().map(|m| m.to.x).fold(f64::NEG_INFINITY, f64::max);
    let struck = posting::verification_report(&world).problems.iter().map(ToString::to_string).filter(|p| p.contains("fixture")).count();
    let out = std::env::temp_dir().join(format!("camcraft_housing_past_end_8079_{}_{body}.nc", std::process::id()));
    let posted = posting::post_setup(&world, &out).map(|_| ()).map_err(|e| e.to_string());
    let _ = std::fs::remove_file(&out);
    (path.notes, high, struck, posted)
}

#[test]
fn a_block_within_the_spindle_housing_s_reach_past_the_end_holds_it_for_the_tangent_leads_and_the_op_posts() {
    let (_, _, struck, posted) = run(RotaryLead::None, true);
    assert_eq!(struck, 0, "lead-off: the housing clears the block");
    posted.unwrap_or_else(|e| panic!("lead-off posts: {e}"));
    for lead in [RotaryLead::TangentArc { radius: 1.0 }, RotaryLead::TangentLine { length: 1.0 }] {
        let (notes, high, struck, posted) = run(lead, true);
        let named = notes.iter().filter(|n| n.contains("is not written") && n.contains(STEEL)).count();
        assert!(named > 0, "{lead:?}: a lead at the block's end is refused by name: {notes:#?}");
        assert!(high <= END + 1e-6, "{lead:?}: no move stands past the held end, as lead-off: X {high:.3}");
        assert_eq!(struck, 0, "{lead:?}: no lead brings the housing into the block");
        posted.unwrap_or_else(|e| panic!("{lead:?}: the op posts, as lead-off does: {e}"));
    }
    // No stated body: the gate sweeps no housing, the block is out of the
    // tool's reach, and that end is free - the arc runs past it, as ruled.
    let (notes, high, struck, posted) = run(RotaryLead::TangentArc { radius: 1.0 }, false);
    assert!(high > END + 0.5, "the arc reaches past the free end: X {high:.3}");
    assert!(!notes.iter().any(|n| n.contains(STEEL)), "no steel end without the housing");
    assert_eq!(struck, 0, "no fixture problem without the housing");
    posted.expect("the op posts without the housing");
}
