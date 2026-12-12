//! The replay's stroke input (#5013, round-4 blocker 1): the GUI's
//! replay timeline reads the machine through
//! `Traverse::from_machine(&posting::machine_value)` - the mirror,
//! whose `travel` is an array `[lo, hi]` and whose `signConvention`
//! sits on each rotary. The strokes the replay's letter walk gets must
//! be the strokes the post's walk gets (`Machine::rotary_travel()`),
//! so the replay draws the branch the NC commands on a stroke-limited
//! machine: a stated +Z rapid, then a feed at A80 B170 on an A
//! -90..90 machine, replays and posts the SAME canonical pair - never
//! the nearer out-of-stroke A100 B-10.
//!
//! Provenance: RS-274 modal rotary words; the branch law is
//! `cl::pose`'s own. Gate map: covers `sim::Traverse::from_machine`
//! on the app's mirror, `cl::pose::letters` and `post::dump`.
//!
//! (A new top-level test file: the pin reads only app's re-exports,
//! and `posting.rs`'s world fixtures carry nothing it needs.)

use camcraft_app::cl::{Move, MoveKind, Toolpath, angles_to_axis, letters};
use camcraft_app::geometry::Point3;
use camcraft_app::post::{self, Dump};
use camcraft_app::posting;
use camcraft_app::sim::Traverse;

#[test]
fn the_replay_strokes_read_the_mirror_the_post_walks() {
    let mch = serde_json::json!({
        "general": { "model": "MIRROR STROKE HEAD" },
        "kinematics": { "default": { "parts": [
            { "id": "a", "name": "A", "type": "rotary", "axis": [1.0, 0.0, 0.0], "travel": { "min": -90.0, "max": 90.0 } },
            { "id": "b", "name": "B", "type": "rotary", "axis": [0.0, 1.0, 0.0], "travel": { "min": -180.0, "max": 180.0 } }
        ] } }
    });
    let m = camcraft_app::machine::parse_mch(&mch.to_string()).expect("the machine parses");
    let mirror = posting::machine_value_for(&("mirror.mch".into(), Some(m.clone())));
    let tr = Traverse::from_machine(&mirror);
    assert_eq!(
        tr.rotary_travel.a,
        Some((-90.0, 90.0)),
        "the mirror's array travel reads: {:?}",
        tr.rotary_travel
    );
    assert_eq!(tr.rotary_travel.b, Some((-180.0, 180.0)));
    // The reviewer's path: a stated +Z rapid, then a feed at A80 B170.
    let pt = |z: f64| Point3 { x: 0.0, y: 0.0, z };
    let up = [0.0, 0.0, 1.0];
    let lean = angles_to_axis([80.0, 170.0, 0.0]).expect("a direction");
    let rapid = Move::new(MoveKind::Rapid, pt(50.0), pt(20.0), None).with_axis(up);
    let feed = Move::new(MoveKind::Feed, pt(20.0), pt(20.0), Some(600.0)).with_axis(lean);
    let moves = vec![rapid, feed];
    // The replay's walk, on the strokes from the mirror.
    let replay: Vec<[f64; 3]> = letters(&moves, &tr.rotary_travel)
        .iter()
        .map(|s| s.to)
        .collect();
    // The record's letters, from the post's own walk input.
    let d = Dump {
        op_name: "F1",
        tool_number: 1,
        tool_name: "BN-0600",
        tool_diameter: 6.0,
        rpm: 8000.0,
        clearance_z: 20.0,
        retract_z: 10.0,
        top_z: 0.0,
        wcs: 1,
        origin: [0.0; 3],
        stock: [-20.0, 20.0, -20.0, 20.0],
        stock_top_z: 0.0,
        rotary_travel: m.rotary_travel(),
        ..Default::default()
    };
    let records = post::dump(&Toolpath::new(moves), &d);
    let posted: Vec<[f64; 3]> = records
        .iter()
        .filter_map(|r| match r {
            post::cnc::Record::Move(mv) => mv.abc.map(|a| [a[0], a[1], a[2]]),
            _ => None,
        })
        .collect();
    assert_eq!(posted.len(), 2, "{posted:?}");
    assert!(
        posted[0].iter().all(|v| v.abs() < 1e-9),
        "the #3300 opening zeros: {posted:?}"
    );
    assert!(
        posted[1]
            .iter()
            .zip([80.0, 170.0, 0.0])
            .all(|(a, b)| (a - b).abs() < 1e-6),
        "the canonical pair, never the out-of-stroke A100: {posted:?}"
    );
    assert_eq!(replay, posted, "the replay draws the posted letters");
}
