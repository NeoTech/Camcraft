//! #2221. Provenance: two axial passes on a synthetic stepped bore, using the field's signed distance.
use super::{FieldPlay, Point3, cube};
use camcraft_app::cl::{Move, MoveKind};
use camcraft_app::stock_play::{PlayInputs, PlayOpPlan};
use camcraft_app::stock_sim::{LatheAxis, LathePlan, LatheProfile};

const NOSE: LatheProfile = LatheProfile::Nose { radius: 0.4 };

fn bore(profile: LatheProfile) -> FieldPlay {
    let pass = |r: f64, kind| Move {
        kind,
        from: Point3::new(r, 0.0, 12.0),
        to: Point3::new(r, 0.0, 2.0),
        feed: Some(100.0),
        arc: None,
        axis: None,
        rotary: None,
    };
    let plan = LathePlan { profile, axis: LatheAxis::new(Point3::ZERO, [0.0, 0.0, 1.0]).expect("spindle") };
    let op = PlayOpPlan {
        name: "ID".into(),
        moves: vec![pass(4.1, MoveKind::Feed), pass(6.0, MoveKind::Feed), pass(7.0, MoveKind::Rapid)],
        radius: plan.feature(),
        ball: false,
        cone: None,
        corner: None,
        drill: false,
        rotary: None,
        lathe: Some(plan),
        undercut: None,
    };
    FieldPlay::from_seed(PlayInputs {
        stock_facets: cube(Point3::new(-8.0, -8.0, 0.0), Point3::new(8.0, 8.0, 12.0)).facets.to_vec(),
        ops: vec![op],
        cell: 0.2,
        part: None,
        tol: Ok(0.01),
        rest: Vec::new(),
        clock: || std::time::Duration::ZERO,
    })
    .expect("field")
}

fn distance(play: &FieldPlay, r: f64, z: f64) -> f64 {
    play.view().stock.distance(Point3::new(r, 0.0, z))
}

#[test]
fn cpu_turning_follows_the_insert_mid_move_and_rewinds() {
    let mut play = bore(NOSE);
    play.seek_to(1, 0.25).expect("quarter");
    assert!(distance(&play, 6.0, 11.0) > 0.0, "the nose already passed this station");
    assert!(distance(&play, 6.0, 7.0) < 0.0, "the nose has not reached halfway");
    let early = distance(&play, 6.0, 7.0);
    play.seek_to(1, 0.75).expect("three quarters");
    assert!(distance(&play, 6.0, 7.0) > 0.0);
    assert!(distance(&play, 6.0, 3.0) < 0.0);
    play.seek_to(1, 0.25).expect("rewind");
    assert_eq!(distance(&play, 6.0, 7.0), early);
    play.seek(2).expect("whole move");
    assert!(distance(&play, 6.0, 3.0) > 0.0);
    assert!(distance(&play, 5.0, 7.0) < 0.0, "a nose alone cannot bridge these passes");
}

#[test]
fn a_declared_edge_cuts_the_gap_only_within_its_reach() {
    let profile = LatheProfile::BoreEdge { radius: 0.4, length: 3.0, angle: 15.0 };
    let mut play = bore(profile);
    play.seek_to(1, 0.25).expect("start second pass");
    assert!(distance(&play, 5.0, 7.0) < 0.0, "stock ahead of the edge");
    assert!(distance(&play, 5.0, 11.0) > 0.0, "stock between the passes cleared behind it");
    play.seek_to(1, 0.75).expect("past halfway");
    assert!(distance(&play, 5.0, 7.0) > 0.0);
    play.seek_to(1, 0.25).expect("repeat quarter");
    assert!(distance(&play, 5.0, 7.0) < 0.0);
    play.seek_to(1, 1.0).expect("end of feed");
    let mut reference = bore(profile);
    reference.seek(2).expect("both passes");
    let checks = [(5.0, 7.0, true), (5.0, 1.0, false), (0.3, 7.0, false), (7.0, 7.0, false)];
    for (k, f) in [(1, 1.0), (2, 0.5), (3, 0.0)] {
        play.seek_to(k, f).expect("feed end and rapid");
        for (r, z, air) in checks {
            let d = distance(&play, r, z);
            assert_eq!(d, distance(&reference, r, z), "rapid cannot cut at {r}, {z}");
            assert!(if air { d > 0.0 } else { d < 0.0 }, "at {r}, {z} the distance is {d}");
        }
    }
}
