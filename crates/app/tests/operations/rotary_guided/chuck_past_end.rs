//! #8079 (the round 3 pre-review's blocker): a chuck tagged as a fixture
//! just past the bar's end holds the tangent leads there, though
//! the stock is stated flush with the bar. On the twisted hexagonal bar
//! (d12.4 stock flush, the BN-0600 ball, the Tormach 770MX + microARC 4
//! through PathPilot) a chuck box from x -60 to -19.5 stands 3.5 mm past
//! the bar's end at -16, clear of the lead-off program. Before, the 1 mm
//! tangent arc and line were planned past that end into the chuck and the
//! post gate refused the whole op; now each lead there is refused by name
//! (the pass keeps its plunge or lift, as lead-off), no move stands past
//! the end, and the op posts. Without the chuck the leads run past the
//! free end, as the user ruled on #8652.
//!
//! Provenance: our own fixtures over our own commands and machine files.

use camcraft_app::commands::{GenerateOperation, History, ImportModel, SelectPost, TagFixture};
use camcraft_app::geometry::{Mesh, Point3, Triangle};
use camcraft_app::model;
use camcraft_app::multiaxis::RotaryLead;
use camcraft_app::operation::OpParams;
use camcraft_app::posting;
use camcraft_app::schema::PostRef;

use super::MICROARC;
use crate::common::twisted_bar::{self, guided, hand_change};

/// The bar's low end, mm along X.
const END: f64 = -16.0;
/// The note's words for a lead held beside workholding.
const STEEL: &str = "by the post gate's own check";

fn with_lead(lead: RotaryLead) -> OpParams {
    let mut p = guided(0.0, None);
    if let OpParams::RotaryGuided { pass_lead, .. } = &mut p {
        *pass_lead = lead;
    }
    p
}

fn cube(lo: Point3, hi: Point3) -> Vec<Triangle> {
    let c = |i: u8| Point3::new(if i & 1 == 0 { lo.x } else { hi.x }, if i & 2 == 0 { lo.y } else { hi.y }, if i & 4 == 0 { lo.z } else { hi.z });
    let q = |a: u8, b: u8, cc: u8, d: u8| [Triangle::new(c(a), c(b), c(cc)), Triangle::new(c(a), c(cc), c(d))];
    [q(0, 2, 3, 1), q(4, 5, 7, 6), q(0, 1, 5, 4), q(2, 6, 7, 3), q(0, 4, 6, 2), q(1, 3, 7, 5)].concat()
}

/// The program's notes, the least X any move reaches, the fixture
/// problems the post gate reads, and whether the setup posts.
fn run(lead: RotaryLead, chuck: bool) -> (Vec<String>, f64, usize, Result<(), String>) {
    let world = twisted_bar::world_on(0, hand_change, with_lead(lead), MICROARC);
    twisted_bar::state_pivot(&world);
    let mut h = History::default();
    h.execute(&world, SelectPost::new(&world, PostRef::Named("Tormach PathPilot".into())).expect("post"));
    if chuck {
        h.execute(&world, ImportModel::from_mesh("chuck", Mesh::from_facets(cube(Point3::new(-60.0, -14.0, -14.0), Point3::new(-19.5, 14.0, 14.0)))));
        h.execute(&world, TagFixture::new(&world, "chuck", None).expect("tag the chuck"));
    }
    h.execute(&world, GenerateOperation::new(&world, "OP").expect("generate"));
    let e = model::find_by_name(&world, "OP").expect("op");
    let path = model::toolpath_of(&world, &e).expect("generated").path;
    let low = path.moves.iter().map(|m| m.to.x).fold(f64::INFINITY, f64::min);
    let struck = posting::verification_report(&world).problems.iter().map(ToString::to_string).filter(|p| p.contains("fixture")).count();
    let out = std::env::temp_dir().join(format!("camcraft_chuck_past_end_8079_{}_{chuck}.nc", std::process::id()));
    let posted = posting::post_setup(&world, &out).map(|_| ()).map_err(|e| e.to_string());
    let _ = std::fs::remove_file(&out);
    (path.notes, low, struck, posted)
}

#[test]
fn a_chuck_tagged_past_a_flush_bar_end_holds_it_for_the_tangent_leads_and_the_op_posts() {
    for lead in [RotaryLead::TangentArc { radius: 1.0 }, RotaryLead::TangentLine { length: 1.0 }] {
        let (notes, low, struck, posted) = run(lead, true);
        let named = notes.iter().filter(|n| n.contains("is not written") && n.contains(STEEL)).count();
        assert!(named > 0, "{lead:?}: a lead at the chuck's end is refused by name: {notes:#?}");
        assert!(low >= END - 1e-6, "{lead:?}: no move stands past the held end, as lead-off: X {low:.3}");
        assert_eq!(struck, 0, "{lead:?}: no lead is planned into the chuck");
        posted.unwrap_or_else(|e| panic!("{lead:?}: the op posts, as lead-off does: {e}"));
    }
    // Without the chuck that end is free: the arc runs past it, as ruled.
    let (notes, low, _, posted) = run(RotaryLead::TangentArc { radius: 1.0 }, false);
    assert!(low < END - 0.5, "the arc reaches past the free end: X {low:.3}");
    assert!(!notes.iter().any(|n| n.contains(STEEL)), "no steel end without the chuck");
    posted.expect("the op posts without the chuck");
}
