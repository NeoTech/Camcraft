//! Synthetic flagged lines including a cycle, ambiguous rapid and a setup
//! limit. Provenance: CamCraft's own NC findings and constant-feed clock.
//! Gate map: covers ui::nc::flags, ui::play_precalc and ui::egui_app::playback_card::timeline.
use super::*;
use camcraft_app::{
    cl::{Move, MoveKind, Toolpath},
    geometry::Point3,
    sim::{Traverse, script},
};

fn fixture() -> Flags {
    let mut tape = Toolpath::default();
    let p = |i: usize| Point3::new(0., 0., i as f64);
    for i in 0..7 {
        tape.moves.push(Move::new(MoveKind::Feed, p(i), p(i + 1), Some(60.)));
    }
    let sc = script([("Cut", &tape)], &Traverse::default());
    let findings: Vec<_> = [
        (4, Kind::Body), (6, Kind::Gouge), (6, Kind::Machine), (10, Kind::PlungeNotJudged),
        (11, Kind::Machine), (12, Kind::Fixture), (99, Kind::Path)
    ].into_iter().map(|(line, kind)| NcFinding { line, section: 0, kind, message: "flag".into() }).collect();
    let lines = [2, 4, 6, 6, 10, 11, 12].map(Some);
    Flags::new(&findings, &lines, &sc)
}

#[test]
fn distinguish_an_unchecked_move_a_limit_and_a_cycle_from_one_contact_block() {
    let f = fixture();
    assert_eq!(f.timed.iter().map(|m| m.line).collect::<Vec<_>>(), [4, 6, 10, 11, 12]);
    assert_eq!(f.on_line(6), Some((&[1, 2][..], 2)));
    assert_eq!(f.on_line(99), Some((&[6][..], 0)));
    assert_eq!(f.risk(1), Some(Risk::Contact));
    assert_eq!(f.risk(2), None, "cycle is not a resolved collision point");
    assert_eq!(f.risk(3), None);
    assert_eq!(f.risk(4), Some(Risk::Unjudged));
    assert_eq!(f.risk(5), None);
    assert_eq!(f.risk(6), Some(Risk::Contact));
    assert_eq!(f.times(Risk::Contact), &[1., 2., 6.]);
    assert_eq!(f.times(Risk::Unjudged), &[4.]);
    assert_eq!(f.times(Risk::Other), &[5.]);
    assert_eq!(f.timed_start(6), Some(2.));
    assert_eq!(f.timed_start(99), None);
    assert_eq!(Risk::of(Kind::RapidInStock), Risk::Contact);
    assert_eq!(Risk::of(Kind::RapidNotJudged), Risk::Unjudged);
}

#[test]
fn initial_untimed_occurrence_is_skipped_when_the_block_has_real_motion() {
    let mut tape = Toolpath::default();
    let p = |i: f64| Point3::new(0., 0., i);
    for (a, b) in [(0., 0.), (0., 2.), (2., 3.)] {
        tape.moves.push(Move::new(MoveKind::Feed, p(a), p(b), Some(60.)));
    }
    let sc = script([("Cut", &tape)], &Traverse::default());
    let finding = NcFinding { line: 8, section: 0, kind: Kind::RapidInStock, message: "flag".into() };
    let f = Flags::new(&[finding], &[Some(8), Some(9), Some(8)], &sc);
    assert_eq!(f.timed_start(8), Some(2.));
    assert_eq!(f.next(0., false, false).map(|m| m.time), f.timed_start(8));
}

#[test]
fn stop_at_first_flag_even_when_a_frame_crosses_a_whole_move_and_its_successor() {
    let mut f = fixture();
    assert!(f.crossed(0., 7., 7., false, false).is_none());
    f.pause = true;
    let go = |start, dt, rev, repeat| f.crossed(start, dt, 7., rev, repeat).map(|m| m.time);
    assert_eq!(go(0., 4., false, false), Some(1.));
    assert_eq!(go(1., 3., false, false), Some(2.));
    assert_eq!(go(2., 1., false, false), None);
    assert_eq!(go(2., 2., false, false), Some(4.));
    assert_eq!(go(6., 6., true, false), Some(5.));
    assert_eq!(go(0., 4., true, true), Some(6.));
    assert_eq!(go(6.5, 1., false, true), None);
    assert_eq!(go(6.5, 1.5, false, true), Some(1.));
    assert_eq!(go(1., 71., true, true), Some(6.));
    assert_eq!(go(6., 71., false, false), None);
    for dt in [0., -1., f64::NAN, f64::INFINITY] {
        assert_eq!(go(0., dt, false, true), None);
    }
}
