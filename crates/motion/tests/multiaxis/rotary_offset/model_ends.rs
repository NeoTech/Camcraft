//! #10435: on each level over the skin of the part, the centre of the
//! ball goes to the two end planes of the model and not past them, so no
//! ring of stock stays there. Gate map: covers
//! camcraft_motion::multiaxis::rotary_offset_ends (the ends of the area)
//! and camcraft_motion::multiaxis::rotary_offset.

use super::*;

use camcraft_motion::cl::{Move, Toolpath};
use camcraft_motion::multiaxis::rotary_offset_in;

/// The bar of the issue: 30 mm across, from X-60 to X0.
const BAR: f64 = 15.0;
const LO: f64 = -60.0;
const HI: f64 = 0.0;
/// The 6 mm ball of the issue, its leave and its stepdown.
const BALL: f64 = 3.0;
const LEAVE: f64 = 0.3;

/// A round solid on the X axis from `lo` to `hi`, by its meridian.
fn laid_round(meridian: &[(f64, f64)]) -> Vec<Triangle> {
    revolve(48, meridian).into_iter().map(|f| Triangle::new(laid(f.a), laid(f.b), laid(f.c))).collect()
}

fn cylinder(r: f64, lo: f64, hi: f64) -> Vec<Triangle> {
    laid_round(&[(0.0, lo), (r, lo), (r, hi), (0.0, hi)])
}

fn rough(strategy: PocketStrategy, top: f64, bottom: f64) -> Pocket3DParams {
    Pocket3DParams { tool_diameter: 2.0 * BALL, stepover: 2.0, stock_to_leave: LEAVE, stepdown: 1.5, strategy, ..params(top, bottom) }
}

fn cuts(path: &Toolpath) -> impl Iterator<Item = &Move> {
    path.moves.iter().filter(|m| m.kind != MoveKind::Rapid)
}

/// The stations of the cutting moves on the level whose tip radius is `rho`.
fn span_at(path: &Toolpath, rho: f64) -> (f64, f64) {
    cuts(path)
        .filter(|m| (tangent_xz(m.to) - rho).abs() < 1e-3)
        .map(|m| m.to.x)
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), x| (lo.min(x), hi.max(x)))
}

/// The tip radii of the levels, outermost first.
fn levels(path: &Toolpath) -> Vec<f64> {
    let mut rs: Vec<f64> = cuts(path).filter(|m| m.kind == MoveKind::Feed).map(|m| tangent_xz(m.to)).collect();
    rs.sort_by(|a, b| b.total_cmp(a));
    rs.dedup_by(|a, b| (*a - *b).abs() < 1e-3);
    rs
}

fn reaches_both_ends(path: &Toolpath, what: &str) {
    let rs = levels(path);
    assert!(rs.len() > 2, "{what}: the ladder has levels: {rs:?}");
    for rho in rs {
        let (lo, hi) = span_at(path, rho);
        assert!((lo - LO).abs() < 1e-3 && (hi - HI).abs() < 1e-3, "{what}: R{rho:.3} cuts {lo:.3}..{hi:.3}, not {LO}..{HI}");
    }
}

#[test]
fn the_ball_reaches_both_end_planes_where_the_bar_goes_on() {
    let stock = cylinder(24.0, LO - 10.0, HI + 10.0);
    for how in [PocketStrategy::Zigzag, PocketStrategy::OffsetRings] {
        let got = rotary_offset_in(&cylinder(BAR, LO, HI), Some(&stock), &rough(how, 8.0, -68.0), &control(0.0, 0.0, None)).expect("roughs");
        reaches_both_ends(&got, &format!("{how:?}"));
    }
}

#[test]
fn no_ring_stays_where_the_stock_ends_with_the_model() {
    let stock = cylinder(24.0, LO, HI);
    let got = rotary_offset_in(&cylinder(BAR, LO, HI), Some(&stock), &rough(PocketStrategy::Zigzag, HI, LO), &control(0.0, 0.0, None)).expect("roughs");
    reaches_both_ends(&got, "flush");
    assert!(got.notes.iter().all(|n| !n.contains("height window")), "the window holds the whole bar: {:?}", got.notes);
}

#[test]
fn a_bar_that_stands_reaches_its_ends_too() {
    let stood = |r: f64, lo: f64, hi: f64| revolve(48, &[(0.0, lo), (r, lo), (r, hi), (0.0, hi)]);
    let got = rotary_offset_in(&stood(BAR, LO, HI), Some(&stood(24.0, LO - 10.0, HI + 10.0)), &rough(PocketStrategy::Zigzag, HI, LO), &control(0.0, 0.0, None))
        .expect("roughs");
    let (lo, hi) = cuts(&got).map(|m| m.to.z).fold((f64::INFINITY, f64::NEG_INFINITY), |(l, h), z| (l.min(z), h.max(z)));
    assert!((lo - LO).abs() < 1e-3 && (hi - HI).abs() < 1e-3, "stations {lo:.3}..{hi:.3}");
}

/// A window side inside the bar keeps its contract (#4687): the edge of
/// the tool, and its leave, stop there. The other side goes to the end.
#[test]
fn a_window_side_inside_the_bar_gets_no_pad() {
    let stock = cylinder(24.0, LO - 10.0, HI + 10.0);
    let got = rotary_offset_in(&cylinder(BAR, LO, HI), Some(&stock), &rough(PocketStrategy::Zigzag, 8.0, -40.0), &control(0.0, 0.0, None)).expect("roughs");
    let (lo, hi) = cuts(&got).map(|m| m.to.x).fold((f64::INFINITY, f64::NEG_INFINITY), |(l, h), x| (l.min(x), h.max(x)));
    assert!((lo - (-40.0 + BALL + LEAVE)).abs() < 1e-3, "the window side: {lo:.3}");
    assert!((hi - HI).abs() < 1e-3, "the end of the model: {hi:.3}");
}

/// A journal at one end and a full end: the levels under the big end
/// never come beside it past the end plane, and the levels over the
/// journal go to the plane of its end.
#[test]
fn a_level_under_the_skin_of_an_end_does_not_pass_that_end() {
    let part = laid_round(&[(0.0, LO), (9.0, LO), (9.0, -35.0), (BAR, -35.0), (BAR, HI), (0.0, HI)]);
    let stock = cylinder(20.0, LO - 30.0, HI + 30.0);
    let got = rotary_offset_in(&part, Some(&stock), &rough(PocketStrategy::Zigzag, 8.0, -68.0), &control(0.0, 0.0, None)).expect("roughs");
    let mut under = 0usize;
    for m in cuts(&got) {
        assert!(m.to.x >= LO - 1e-3 && m.to.x <= HI + 1e-3, "past an end plane: {:?}", m.to);
        if tangent_xz(m.to) < BAR + LEAVE - 1e-3 {
            under += 1;
            assert!(m.to.x <= -35.0 - BALL + 1e-3, "a level under the skin of the big end came to it: {:?}", m.to);
        }
    }
    assert!(under > 8, "levels beside the big end: {under}");
    let rho = levels(&got).into_iter().next_back().expect("a level");
    assert!((span_at(&got, rho).0 - LO).abs() < 1e-3, "the last level R{rho:.3} stops short of the journal's end");
}
