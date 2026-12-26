//! #8079: a project saved with the stored `tangential` lead - the half
//! circle, "Half circle" in the UI - opens as that lead and posts the
//! program main posted, so the new tangent arc and tangent line leave a
//! saved job's program as it was. Rotary Guided (a 0.5 mm half circle)
//! and Rotary Flow on the neck band (a 1 mm half circle), both on the
//! laid bar of `rotary_bar` on the Tormach 770MX + microARC 4 through
//! the PathPilot post.
//!
//! The fixtures were written on main 794570ccbb (before #8079) by the
//! ignored generator below, with the cached moves stripped so this build
//! plans them again: `*_half_circle_8079.camproj` (the project as main
//! saved it, its whitespace stripped) and `*_half_circle_8079.nc` (the
//! program main posted). The
//! NC is compared with the golden law of `golden` (the platform rounding
//! of the wrapped A only).
//!
//! Provenance: our own fixtures over our own commands and machine files.

use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, LoadMachine, SelectPost, SetStock};
use camcraft_app::geometry::{Mesh, Point3, quat_from_axis_angle};
use camcraft_app::model;
use camcraft_app::multiaxis::RotaryLead;
use camcraft_app::operation::OpParams;
use camcraft_app::schema::{Location, PostRef};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use flecs_ecs::prelude::World;

use super::super::MICROARC;
use super::same;
use crate::common::rotary_bar::{self, BAR_R, HALF_L};
use crate::common::twisted_bar;

const SAVED: [(&str, &str, &str, f64); 2] = [
    (
        "guided",
        include_str!("../../fixtures/rotary_guided_half_circle_8079.camproj"),
        include_str!("../../fixtures/rotary_guided_half_circle_8079.nc"),
        0.5,
    ),
    (
        "flow",
        include_str!("../../fixtures/rotary_flow_half_circle_8079.camproj"),
        include_str!("../../fixtures/rotary_flow_half_circle_8079.nc"),
        1.0,
    ),
];

fn lead_of(world: &World) -> RotaryLead {
    let e = model::find_by_name(world, "OP").expect("op");
    match model::operation_of(world, &e).expect("operation").params {
        OpParams::RotaryGuided { pass_lead, .. } | OpParams::RotaryFlow { pass_lead, .. } => pass_lead,
        other => panic!("a rotary lead kind expected, got {other:?}"),
    }
}

fn post(world: &World, kind: &str) -> String {
    let mut h = History::default();
    h.execute(world, GenerateOperation::new(world, "OP").expect("generate"));
    let out = std::env::temp_dir().join(format!("camcraft_half_circle_8079_{kind}_{}.nc", std::process::id()));
    let posted = camcraft_app::posting::post_setup(world, &out);
    let _ = std::fs::remove_file(&out);
    posted.unwrap_or_else(|e| panic!("{kind}: the half circle program posts: {e}")).program
}

#[test]
fn a_saved_tangential_lead_opens_as_the_half_circle_and_posts_mains_program() {
    for (kind, text, want, radius) in SAVED {
        let key = text.find("\"pass_lead\"").unwrap_or_else(|| panic!("{kind}: the fixture states its lead"));
        let stored: String = text[key..].chars().filter(|c| !c.is_whitespace()).take(40).collect();
        assert!(stored.starts_with("\"pass_lead\":{\"tangential\""), "{kind}: the stored name: {stored}");
        let world = camcraft_app::world::new_world();
        camcraft_app::project::open(&world, text).expect("the saved project opens");
        assert_eq!(lead_of(&world), RotaryLead::Tangential { radius }, "{kind}: `tangential` reads as the half circle");
        let nc = post(&world, kind);
        same(&nc, want).unwrap_or_else(|why| panic!("{kind}: the half circle's program moved from main's: {why}"));
        // The fixture exercises the half circle: leads are written.
        let e = model::find_by_name(&world, "OP").expect("op");
        let notes = model::toolpath_of(&world, &e).expect("generated").path.notes.join("\n");
        let led = notes.split(&format!("tangential leads of {radius:.3} mm radius - ")).nth(1).and_then(|t| t.split(' ').next()?.parse::<usize>().ok());
        assert!(led.is_some_and(|n| n > 0), "{kind}: no half circle lead-in is written: {notes}");
        assert!(nc.lines().count() > 40, "{kind}: a whole program");
    }
}

/// The laid bar of `rotary_bar` (the suite of the pre-#7409 fixtures)
/// on the microARC with `kind`'s op "OP" and a half circle of `radius`:
/// Rotary Flow on the neck band, Rotary Guided steered by its guides.
fn bar_world(kind: rotary_bar::Kind, radius: f64) -> World {
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    let tool = catalog().into_iter().find(|(n, _)| *n == "BN-0600").map(|(_, t)| t).expect("catalog ball");
    h.execute(&world, AddTool::new(&world, "BN-0600", tool).expect("tool"));
    h.execute(&world, LoadMachine::builtin(&world, MICROARC).expect("machine"));
    let loc = Location { pos: Point3::new(-HALF_L, 0.0, 0.0), rot: quat_from_axis_angle(1, std::f64::consts::FRAC_PI_2) };
    let stock = SetStock::new(&world, StockShape::Cylinder { diameter: 2.0 * BAR_R, height: 2.0 * HALF_L }, loc);
    h.execute(&world, stock.expect("bar stock"));
    h.execute(&world, ImportModel::from_mesh("bar", Mesh::from_facets(rotary_bar::laid_at(72))));
    let mut p = rotary_bar::params(kind);
    let src = match &mut p {
        OpParams::RotaryFlow { pass_lead, .. } => {
            *pass_lead = RotaryLead::Tangential { radius };
            rotary_bar::band_picks(&world)
        }
        OpParams::RotaryGuided { pass_lead, .. } => {
            *pass_lead = RotaryLead::Tangential { radius };
            rotary_bar::guide_picks(&world)
        }
        other => panic!("a rotary lead kind expected, got {other:?}"),
    };
    h.execute(&world, CreateOperation::new(&world, "OP", "BN-0600", src, p).expect("create"));
    world
}

/// Writes the fixtures into `CAMCRAFT_8079_FIXTURES_OUT`: run on main
/// (before #8079) to record main's projects and programs.
#[test]
#[ignore = "fixture writer: opt-in with CAMCRAFT_8079_FIXTURES_OUT, run on main"]
fn write_half_circle_fixtures_8079() {
    let Some(out) = std::env::var_os("CAMCRAFT_8079_FIXTURES_OUT").map(std::path::PathBuf::from) else { return };
    for (kind, world) in [("guided", bar_world(rotary_bar::Kind::Guided, 0.5)), ("flow", bar_world(rotary_bar::Kind::Flow, 1.0))] {
        twisted_bar::state_pivot(&world);
        let mut h = History::default();
        h.execute(&world, SelectPost::new(&world, PostRef::Named("Tormach PathPilot".into())).expect("post"));
        let saved = camcraft_app::project::save_text(&world).expect("save");
        // The cached moves are stripped: the build under test plans again.
        let fresh = camcraft_app::world::new_world();
        camcraft_app::project::open(&fresh, &saved).expect("reopen");
        let text = camcraft_app::project::save_text(&fresh).expect("resave");
        let nc = post(&fresh, kind);
        std::fs::write(out.join(format!("rotary_{kind}_half_circle_8079.camproj")), text).expect("write the project");
        std::fs::write(out.join(format!("rotary_{kind}_half_circle_8079.nc")), nc).expect("write the program");
    }
}
