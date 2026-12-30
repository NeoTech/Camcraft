//! #9366: a Circular vault with a tiny stepdown gives helixes of about a
//! thousand turns. The crossing reading compared each turn with each other
//! turn and ran for minutes. It now reads a few turns at a time, against the
//! earlier turns at their depths, and can be cancelled.
//!
//! Gate map (#9366): covers motion::machining2d (circular, circular_helix,
//! circular_levels).
//!
//! Provenance: the inputs of issue #9366 and our own neutral disc.

use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::sync::mpsc;
use std::time::Duration;

use camcraft_motion::cancel::Scope;
use camcraft_motion::cl::Toolpath;
use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::links::Links;
use camcraft_motion::machining2d::{CircularParams, GenError, PassStart, circular};

/// A vault disc with a Helix entry and a Helix transition at the pitch of one
/// stepdown, down to `bottom`.
fn disc(radius: f64, helix_radius: f64, stepdown: f64, bottom: f64) -> CircularParams {
    let mut links = Links::PLANAR;
    links.approach.plunge_height = 5.0;
    links.approach.helix_pitch = stepdown;
    links.transition = Some(Entry3D::Helix);
    links.helix_pitch = stepdown;
    CircularParams {
        center: Point2::new(0.0, 0.0),
        radius,
        vault: true,
        bottom_z: bottom,
        top_z: 0.0,
        tool_diameter: 10.0,
        stock_to_leave: 0.0,
        stepover: 3.0,
        stepdown,
        clearance_z: 15.0,
        retract_z: None,
        feed: 800.0,
        plunge_feed: 200.0,
        climb: true,
        pass_start: PassStart::Outside,
        entry: Entry3D::Helix,
        helix_radius,
        links,
    }
}

fn plan(p: &CircularParams) -> Result<Toolpath, GenError> {
    let h = p.radius + 5.0;
    let q = Point2::new;
    let block = Region::new(vec![Loop::new(vec![q(-h, -h), q(h, -h), q(h, h), q(-h, h)]).unwrap()]).unwrap();
    circular(&block, p)
}

/// Five rings and five levels at a stepdown of 0.0051 mm, stated as the pitch:
/// the rings cross, and the refusal says so while the user still waits for it.
/// The limit of time is many times what the job takes in a debug build.
#[test]
fn a_vault_with_thousands_of_turns_on_five_rings_answers() {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let got = plan(&disc(18.474, 3.0, 0.0051, -5.0 * 0.0051));
        tx.send(got.map(|t| t.moves.len()).map_err(|e| format!("{e:?}")))
    });
    let got = rx.recv_timeout(Duration::from_secs(60)).expect("no answer in 60 s");
    let why = match got {
        Ok(moves) => panic!("planned with {moves} moves"),
        Err(why) => why,
    };
    assert!(why.contains("crosses the descent of an earlier ring"), "{why:.300}");
}

#[test]
fn a_cancelled_vault_stops_between_its_levels() {
    let _scope = Scope::install(Arc::new(AtomicBool::new(true)));
    let got = plan(&disc(18.474, 3.0, 1.5, -12.0));
    assert!(matches!(got, Err(GenError::Cancelled)), "{got:?}");
}

/// A cancel point stands after each level and after each ring, so a cancel
/// during a long reading ends the job.
#[test]
fn a_vault_has_a_cancel_point_at_each_level_and_ring() {
    let before = camcraft_motion::cancel::inner_points_reached();
    plan(&disc(11.0, 1.4, 1.0, -3.0)).unwrap();
    assert_eq!(camcraft_motion::cancel::inner_points_reached() - before, 3, "two levels and one ring");
}
