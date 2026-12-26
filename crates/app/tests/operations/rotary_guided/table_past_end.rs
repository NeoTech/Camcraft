//! #8079 (the round 5 pre-review's S1): a FIXED box holds a tangent lead
//! only where the upright tool strikes it. The
//! post gate judges fixed steel in the machine frame, each pose turned
//! about A onto machine +Z, so on a table-rotary 4-axis machine the tool
//! stays over the axis on the spindle side. On the shipped Grbl 4-axis
//! template the machine table tops the Z travel at -100, 100 mm under the
//! A line: read as if it turned with the part, it held both ends of the
//! twisted bar (the BN-0600, default heights) and no lead was written
//! past either free end (58 of 58 steel-end notes). Now both ends are
//! free there and the 1 mm tangent arc and line run past them, with no
//! fixture problem, and the op posts (the A travel widened to +-360, as
//! `grbl` does for this bar). A fixed block past the high end at the
//! holder's height (X 38.7..300, Z 60..105, clearance Z130) stands in
//! the way of the holder (R 22) of a lead past that end: those leads are
//! held, by name, and the op posts. Lead-off's holder stops short of it.
//!
//! Provenance: our own fixtures over our own commands and machine files.

use camcraft_app::commands::{GenerateOperation, History, ImportModel, LoadMachine, SelectPost, SetFixtureFixed, SetSetupNoseToAxis, TagFixture};
use camcraft_app::geometry::{Mesh, Point3, Triangle};
use camcraft_app::model;
use camcraft_app::multiaxis::RotaryLead;
use camcraft_app::operation::{Height, OpParams};
use camcraft_app::posting;
use camcraft_app::schema::PostRef;

use crate::common::twisted_bar::{self, guided, hand_change};

/// The bar's ends, mm along X.
const END: f64 = 16.0;
/// The note's words for a lead held beside workholding.
const STEEL: &str = "by the post gate's own check";

fn with_lead(lead: RotaryLead, block: bool) -> OpParams {
    let mut p = guided(0.0, None);
    if let OpParams::RotaryGuided { pass_lead, clearance_z, .. } = &mut p {
        *pass_lead = lead;
        if block {
            *clearance_z = Height::fixed(130.0);
        }
    }
    p
}

fn cube(lo: Point3, hi: Point3) -> Vec<Triangle> {
    let c = |i: u8| Point3::new(if i & 1 == 0 { lo.x } else { hi.x }, if i & 2 == 0 { lo.y } else { hi.y }, if i & 4 == 0 { lo.z } else { hi.z });
    let q = |a: u8, b: u8, cc: u8, d: u8| [Triangle::new(c(a), c(b), c(cc)), Triangle::new(c(a), c(cc), c(d))];
    [q(0, 2, 3, 1), q(4, 5, 7, 6), q(0, 1, 5, 4), q(2, 6, 7, 3), q(0, 4, 6, 2), q(1, 3, 7, 5)].concat()
}

/// The program's steel-end notes, the least and the most X any move
/// reaches, the fixture problems the post gate reads, and whether the
/// setup posts through Grbl 1.1. `block`: the fixed block past the high end.
fn run(lead: RotaryLead, block: bool) -> (usize, f64, f64, usize, Result<(), String>) {
    let mch = std::env::temp_dir().join(format!("table_past_end_8079_{}_{block}.mch", std::process::id()));
    let file = include_str!("../../../../../assets/machines/grbl-4axis.mch").replace(r#""min": -180.0, "max": 180.0"#, r#""min": -360.0, "max": 360.0"#);
    std::fs::write(&mch, file).expect("write the machine");
    let world = twisted_bar::world(0, hand_change, with_lead(lead, block), |w, h| h.execute(w, LoadMachine::from_file(w, &mch).expect("machine")));
    let _ = std::fs::remove_file(&mch);
    twisted_bar::state_pivot(&world);
    let mut h = History::default();
    h.execute(&world, SetSetupNoseToAxis::new(&world, "Setup1", Some(250.0)).expect("the setup's measurement"));
    h.execute(&world, SelectPost::new(&world, PostRef::Named("Grbl 1.1".into())).expect("post"));
    if block {
        h.execute(&world, ImportModel::from_mesh("block", Mesh::from_facets(cube(Point3::new(38.7, -200.0, 60.0), Point3::new(300.0, 200.0, 105.0)))));
        h.execute(&world, TagFixture::new(&world, "block", None).expect("tag the block"));
        h.execute(&world, SetFixtureFixed::new(&world, "block", true).expect("the block stands still"));
    }
    h.execute(&world, GenerateOperation::new(&world, "OP").expect("generate"));
    let e = model::find_by_name(&world, "OP").expect("op");
    let path = model::toolpath_of(&world, &e).expect("generated").path;
    let xs = || path.moves.iter().map(|m| m.to.x);
    let (low, high) = (xs().fold(f64::INFINITY, f64::min), xs().fold(f64::NEG_INFINITY, f64::max));
    let steel = path.notes.iter().filter(|n| n.contains(STEEL)).count();
    let struck = posting::verification_report(&world).problems.iter().map(ToString::to_string).filter(|p| p.contains("fixture")).count();
    let out = std::env::temp_dir().join(format!("table_past_end_8079_{}_{block}.nc", std::process::id()));
    let posted = posting::post_setup(&world, &out).map(|_| ()).map_err(|e| e.to_string());
    let _ = std::fs::remove_file(&out);
    (steel, low, high, struck, posted)
}

#[test]
fn the_table_under_the_axis_leaves_both_ends_free_and_a_fixed_block_within_the_holder_s_reach_holds_its_end() {
    let (_, _, _, struck, posted) = run(RotaryLead::None, true);
    assert_eq!(struck, 0, "lead-off: the block is clear");
    posted.unwrap_or_else(|e| panic!("lead-off posts: {e}"));
    for lead in [RotaryLead::TangentArc { radius: 1.0 }, RotaryLead::TangentLine { length: 1.0 }] {
        let (steel, low, high, struck, posted) = run(lead, false);
        assert_eq!(steel, 0, "{lead:?}: the table 100 mm under the A line holds neither end");
        assert!(low < -END - 0.1 && high > END + 0.1, "{lead:?}: leads run past both free ends: X {low:.3} .. {high:.3}");
        assert_eq!(struck, 0, "{lead:?}: no lead brings the tool into the table");
        posted.unwrap_or_else(|e| panic!("{lead:?}: the op posts: {e}"));
        let (steel, low, high, struck, posted) = run(lead, true);
        assert!(steel > 0, "{lead:?}: the fixed block within the holder's reach holds the high end, by name");
        assert!(high <= END + 1e-6 && low < -END - 0.1, "{lead:?}: the high end held, the low one free: X {low:.3} .. {high:.3}");
        assert_eq!(struck, 0, "{lead:?}: no fixture problem with the block");
        posted.unwrap_or_else(|e| panic!("{lead:?}: the op posts with the block: {e}"));
    }
}
