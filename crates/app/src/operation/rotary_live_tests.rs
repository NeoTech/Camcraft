//! Pins of the live rotary read's memos (#7667): the law runs once for
//! one full input, on whatever thread, each input counts, and a read
//! that was refused is tried again. Our own fixtures.

use std::cell::Cell;

use super::*;
use crate::cl::Move;
use crate::geometry::{Point3, cube};

fn path(axis: [f64; 3], rotary: Option<f64>) -> Toolpath {
    let m = Move { rotary, kind: MoveKind::Feed, from: Point3::ZERO, to: Point3::new(1.0, 0.0, 0.0), feed: Some(100.0), arc: None, axis: Some(axis) };
    Toolpath { moves: vec![m], ..Toolpath::default() }
}

#[test]
fn the_law_runs_once_for_one_input_and_each_input_counts() {
    let mesh = |z: f64| cube(Point3::ZERO, Point3::new(1.0, 1.0, z)).facets.to_vec();
    let (part, other) = (mesh(1.0), mesh(2.0));
    let up = [0.0, 0.0, 1.0];
    // Whether the law ran for this input.
    let ran = |p: &Toolpath, meshes: (&[Triangle], Option<&[Triangle]>), rest: &str| {
        let runs = Cell::new(false);
        let w = once(p, meshes, rest, || { runs.set(true); vec![Warning::Gouge { at: 7 }] });
        assert_eq!(w, vec![Warning::Gouge { at: 7 }]);
        runs.get()
    };
    let p = path(up, None);
    assert!(ran(&p, (&part, None), "rotary_live pin"));
    assert!(!ran(&p, (&part, None), "rotary_live pin"));
    let there = std::thread::scope(|s| s.spawn(|| ran(&p, (&part, None), "rotary_live pin")).join());
    assert_eq!(there.ok(), Some(false), "the generating worker pays for the reader");
    assert!(ran(&p, (&part, None), "rotary_live pin, another chain"));
    assert!(ran(&p, (&other, None), "rotary_live pin"));
    assert!(ran(&p, (&part, Some(&other)), "rotary_live pin"));
    assert!(ran(&path([0.0, 1.0, 0.0], None), (&part, None), "rotary_live pin"));
    assert!(ran(&path(up, Some(0.0)), (&part, None), "rotary_live pin"));
}

#[test]
fn a_refused_read_is_tried_again() {
    let key = 0x7667;
    let gouge = vec![Warning::Gouge { at: 3 }];
    assert!(kept_or(key, || Err(GenError::Invalid("the machine states no nose_to_axis".into()))).is_err());
    assert_eq!(kept_or(key, || Ok(gouge.clone())).ok(), Some(gouge.clone()), "read again once it can be");
    assert_eq!(kept_or(key, || Err(GenError::Invalid("not run".into()))).ok(), Some(gouge), "then kept");
}
