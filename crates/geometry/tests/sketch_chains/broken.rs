//! #10249: which open chains and lost pieces are an outline with a fault, and which are lines.
//! Provenance: hand-built sketches of our own.

use super::common::*;
use camcraft_geometry::drawing::LayeredEntity as LayeredPrimitive;
use camcraft_geometry::sketch_chains::{BrokenBy, BrokenOutline, ChainError, ChainOptions, broken_outlines, chain};
use std::f64::consts::PI;

type At = (f64, f64);
/// The corners of a square with a side of 10.
const SQUARE: [At; 4] = [(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0)];

fn read(input: &[LayeredPrimitive]) -> Vec<BrokenOutline> {
    let chains = chain(input, ChainOptions::default()).unwrap();
    broken_outlines(input, &chains, 0.01).unwrap()
}

fn path(layer: &str, pts: &[At]) -> Vec<LayeredPrimitive> {
    pts.windows(2).map(|w| line(layer, w[0].0, w[0].1, w[1].0, w[1].1)).collect()
}

/// The square whose last side ends at `last`.
fn square(last: At) -> Vec<LayeredPrimitive> {
    let mut pts = SQUARE.to_vec();
    pts.push(last);
    path("cut", &pts)
}

fn one(tag: &str, input: &[LayeredPrimitive]) -> BrokenOutline {
    let mut all = read(input);
    assert_eq!(all.len(), 1, "{tag}: {all:?}");
    all.remove(0)
}

fn none(tag: &str, input: &[LayeredPrimitive]) {
    let all = read(input);
    assert!(all.is_empty(), "{tag}: {all:?}");
}

/// The four sides of the square, each `short` of its corners.
fn sides(short: f64) -> Vec<LayeredPrimitive> {
    let (a, b) = (short, 10.0 - short);
    vec![line("cut", a, 0.0, b, 0.0), line("cut", 10.0, a, 10.0, b), line("cut", b, 10.0, a, 10.0), line("cut", 0.0, b, 0.0, a)]
}

#[test]
fn a_gap_is_closed_by_a_bridge() {
    for gap in [0.02, 0.5, 3.0, 9.0] {
        let found = one("gap", &square((0.0, gap)));
        let BrokenBy::Gap(a, b) = found.by else { panic!("{found:?}") };
        near((a.x - b.x).hypot(a.y - b.y), gap);
        assert_eq!((found.layer.as_str(), found.at.x), ("cut", 0.0));
        // The chain, and the bridge.
        let lines = found.lines(0.01, |_| false);
        assert_eq!((lines.len(), lines[0].len(), lines[1].len()), (2, 5, 2));
        near(lines[1].iter().map(|p| p.y).fold(0.0, f64::max), gap);
    }
    one("a side is missing", &path("cut", &SQUARE));
    one("three quarters of a circle", &[arc("cut", 0.0, 0.0, 5.0, 0.0, 1.5 * PI)]);
    one("the ends cross at the corner", &path("cut", &[(0.0, -2.0), (0.0, 10.0), (10.0, 10.0), (10.0, 0.0), (-2.0, 0.0)]));
}

#[test]
fn an_outline_with_a_gap_at_each_corner_is_one_outline() {
    let found = one("four", &sides(0.4));
    assert_eq!(found.lines(0.01, |_| false).len(), 8, "four sides and four bridges");
    one("the corners are open by more than the link", &sides(1.5));
    let past = [line("cut", -0.6, 0.0, 10.6, 0.0), line("cut", 10.0, 0.0, 10.0, 10.0), line("cut", 10.6, 10.0, -0.6, 10.0), line("cut", 0.0, 10.0, 0.0, 0.0)];
    one("two sides go past the corners", &past);
    none("the gaps are longer than a third of the sides", &sides(2.3));
    // One side stops at each corner, and the next one starts 3 mm behind it.
    let turned = [line("cut", 0.0, 0.0, 17.0, 0.0), line("cut", 20.0, 0.0, 20.0, 17.0), line("cut", 20.0, 20.0, 3.0, 20.0), line("cut", 0.0, 20.0, 0.0, 3.0)];
    one("turned", &turned);
}

#[test]
fn a_branch_and_a_crossing_are_named_with_their_place() {
    let mut branch = square((0.0, 0.0));
    branch.push(line("cut", 10.0, 10.0, 13.0, 13.0));
    let found = one("branch", &branch);
    assert_eq!((found.at.x, found.at.y), (10.0, 10.0));
    assert!(matches!(found.by, BrokenBy::Lost(ChainError::Branch { degree: 3, .. })));
    assert_eq!(found.lines(0.01, |_| false).len(), 5, "the extra line too");

    let bow = path("cut", &[(0.0, 0.0), (10.0, 10.0), (10.0, 0.0), (0.0, 10.0), (0.0, 0.0)]);
    let found = one("bow tie", &bow);
    assert_eq!((found.at.x, found.at.y), (5.0, 5.0));
    assert!(matches!(found.by, BrokenBy::Lost(ChainError::SelfCrossing { .. })));

    // A bow tie sweeps no area, and it is still an outline when one more line starts at it.
    let mut both = bow;
    both.push(line("cut", 10.0, 10.0, 13.0, 13.0));
    one("a bow tie with one more line", &both);
    // A gap, and a branch at a different corner.
    let mut gap = square((0.0, 0.5));
    gap.push(line("cut", 10.0, 10.0, 13.0, 13.0));
    one("a gap and a branch", &gap);
}

#[test]
fn an_outline_on_two_layers_is_one_outline() {
    let mut input = path("a", &SQUARE[..3]);
    input.extend(path("b", &[SQUARE[2], SQUARE[3], SQUARE[0]]));
    let found = one("layers", &input);
    assert_eq!(found.by, BrokenBy::Layers);
    // A chain that is picked by itself is left out, and its bridges.
    let chains = chain(&input, ChainOptions::default()).unwrap();
    assert_eq!(found.lines(0.01, |id| id == chains.open[0].id).len(), 1);
}

#[test]
fn an_open_line_is_no_outline() {
    let (c, s) = (2.5 * 0.17f64.cos(), 2.5 * 0.17f64.sin());
    let narrow = vec![line("dim", 0.0, 0.0, 5.0, 0.2), line("dim", 0.0, 0.0, 5.0, -0.2), line("dim", 0.0, 0.0, 9.0, 0.0)];
    let dimension = vec![
        line("dim", 0.0, 0.0, 40.0, 0.0),
        line("dim", 0.0, 0.0, c, s), line("dim", 0.0, 0.0, c, -s),
        line("dim", 40.0, 0.0, 40.0 - c, s), line("dim", 40.0, 0.0, 40.0 - c, -s),
        line("dim", 0.0, -1.0, 0.0, 9.0), line("dim", 40.0, -1.0, 40.0, 9.0),
    ];
    let cases: Vec<(&str, Vec<LayeredPrimitive>)> = vec![
        ("a centre line", vec![line("c", -5.0, 0.0, 5.0, 0.0)]),
        ("crossed centre lines", vec![line("c", -5.0, 0.0, 5.0, 0.0), line("c", 0.0, -5.0, 0.0, 5.0)]),
        ("centre lines from the middle", vec![line("c", 0.0, 0.0, 5.0, 0.0), line("c", 0.0, 0.0, -5.0, 0.0), line("c", 0.0, 0.0, 0.0, 5.0)]),
        ("dashes", (0..6).map(|k| f64::from(k) * 3.0).map(|x| line("c", x, 0.0, x + 2.2, 0.0)).collect()),
        ("a short line", vec![line("c", 0.0, 0.0, 0.3, 0.0)]),
        ("a dimension with open arrowheads", dimension),
        ("a dimension with a narrow arrowhead", narrow),
        ("a leader", path("n", &[(0.0, 0.0), (6.0, 6.0), (12.0, 6.0)])),
        ("one arrowhead", path("n", &[(c, s), (0.0, 0.0), (c, -s)])),
        ("a narrow one", path("n", &[(5.0, 0.2), (0.0, 0.0), (5.0, -0.2)])),
        ("an angle", vec![line("n", 0.0, 0.0, 8.0, 0.0), line("n", 0.0, 0.0, 0.0, 8.0), arc("n", 0.0, 0.0, 5.0, 0.0, 0.5 * PI)]),
        ("a hatch", (0..12).map(|k| f64::from(k) * 0.8).map(|y| line("n", 0.1 * y, y, 20.0 - 0.1 * y, y)).collect()),
        ("a wide hatch", (0..6).map(|k| f64::from(k) * 2.0).map(|y| line("n", y, y, 20.0 + y, y)).collect()),
        ("a small angle", vec![line("n", 0.0, 0.0, 3.2, 0.0), line("n", 0.0, 0.0, 0.0, 3.2), arc("n", 0.0, 0.0, 2.3, 0.0, 0.5 * PI)]),
        ("a half circle", vec![arc("n", 0.0, 0.0, 5.0, 0.0, PI)]),
        ("a zigzag", path("n", &[(0.0, 0.0), (1.0, 9.0), (2.0, 0.0), (3.0, 9.0), (4.0, 0.0), (5.0, 9.0)])),
        ("an s", path("n", &[(0.0, 0.0), (5.0, 0.0), (5.0, 5.0), (0.0, 5.0), (0.0, 10.0), (5.0, 10.0)])),
    ];
    for (tag, input) in cases {
        none(tag, &input);
    }
}

#[test]
fn a_line_that_is_drawn_again_goes_round_nothing() {
    let half = |layer: &str| vec![line(layer, 0.0, 0.0, 4.0, 0.0), line(layer, 4.0, 0.0, 10.0, 0.0)];
    let with = |more: Vec<LayeredPrimitive>| { let mut all = vec![line("a", 0.0, 0.0, 10.0, 0.0)]; all.extend(more); all };
    none("on a second layer", &with(vec![line("b", 0.0, 0.0, 10.0, 0.0)]));
    none("in two pieces", &with(half("a")));
    none("in two pieces on a second layer", &with(half("b")));
    none("a hair off", &with(vec![line("a", 0.0, 0.004, 10.0, 0.004), line("a", 10.0, 0.0, 15.0, 3.0)]));
    none("there and back", &path("a", &[(0.0, 0.0), (10.0, 0.0), (6.0, 0.0), (0.0, 0.0)]));
    let turn = |layer: &str, from: f64, to: f64| arc(layer, 0.0, 0.0, 5.0, from, to - from);
    none("an arc", &[turn("a", 0.0, 2.0), turn("b", 0.0, 1.0), turn("b", 1.0, 2.0)]);
    // A part of a side that is drawn again takes nothing from the outline.
    let mut twice = square((0.0, 0.0));
    twice.push(line("cut", 0.0, 0.0, 6.0, 0.0));
    one("a side in part", &twice);
}

#[test]
fn a_clean_drawing_has_no_broken_outline() {
    let mut input = square((0.0, 0.0));
    input.push(circle("hole", 5.0, 5.0, 2.0));
    none("clean", &input);
}
