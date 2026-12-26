//! #8510 follow-up: untouched stock sections that are empty (a part taller
//! than its stock, or no earlier cut at that region) keep `part.union(stock)`
//! so `judge` preserves `main`'s findings; `cut_sections` subtracts each
//! earlier cut from `part.union(stock)` per region, so an earlier cut at
//! one location never removes material from an untouched body elsewhere.
//! Provenance: our own fixtures matching PR #8585 review probes.

use super::*;
use crate::cl::{MoveKind, PathBuilder};
use crate::geo2d::Loop;
use crate::geometry::Point3;

const K: f64 = 0.2;
const ZS: [f64; 3] = [0.001, 6.0, 11.999];

fn rect_loop(x0: f64, y0: f64, x1: f64, y1: f64) -> Loop {
    Loop::new(vec![Point2::new(x0, y0), Point2::new(x1, y0), Point2::new(x1, y1), Point2::new(x0, y1)]).expect("loop")
}

fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Region {
    Region::new(vec![rect_loop(x0, y0, x1, y1)]).expect("region")
}

fn square_loop(h: f64) -> Loop {
    rect_loop(-h, -h, h, h)
}

fn square(h: f64) -> Region {
    rect(-h, -h, h, h)
}

fn path_at(cx: f64, h: f64, start: Point2) -> Toolpath {
    let p = |x: f64, y: f64| Point3::new(x, y, 0.0);
    let mut b = PathBuilder::new(p(start.x, start.y));
    for (x, y) in [(cx - h, 0.0), (cx - h, -h), (cx + h, -h), (cx + h, h), (cx - h, h), (cx - h, 0.0), (start.x, start.y)] {
        b.push(MoveKind::Feed, p(x, y), None);
    }
    b.finish()
}

fn path(h: f64, start: Point2) -> Toolpath {
    path_at(0.0, h, start)
}

fn stock_rows(part: &Region, stocks: [Region; 3]) -> Vec<WireSection> {
    ZS.into_iter().zip(stocks).map(|(z, s)| WireSection { z, part: part.clone(), stock: Some(s), material: None }).collect()
}

fn job(side: CutSide, tp: &Toolpath, start: Point2, sections: Vec<WireSection>, cutoff_from: Option<usize>) -> WireVerdict {
    judge(&WireJob {
        path: tp,
        kerf_offset: K,
        skim_offsets: Vec::new(),
        side,
        start: Some(start),
        sections,
        burnout: false,
        cutoff_from,
        capture: true,
        taper: false,
        verify_tol: 0.0,
        taper_chord: false,
    })
}

/// Captured untabbed die plate with untouched empty stock at upper/lower
/// heights (`SSE`, `SEE`, `ESS`) matches `main` and reports `NothingFreed`.
#[test]
fn untouched_partial_stock_keeps_die_plate_nothing_freed() {
    let plate = Region::new(vec![square_loop(15.0), square_loop(5.0)]).expect("plate");
    let s = square(15.0);
    let e = Region::empty();
    let start = Point2::new(0.0, 0.0);
    let tp = path(5.0 - K, start);
    for (label, stocks, expect_z) in [
        ("SSE", [s.clone(), s.clone(), e.clone()], 11.999),
        ("SEE", [s.clone(), e.clone(), e.clone()], 6.0),
        ("ESS", [e.clone(), s.clone(), s.clone()], 0.001),
    ] {
        let v = job(CutSide::Die, &tp, start, stock_rows(&plate, stocks), None);
        assert_eq!(v.findings, vec![WireFinding::NothingFreed { z: expect_z }], "{label}: {v:?}");
    }
}

/// Untouched empty stock (`EEE`, `material: None`) keeps `main`'s
/// `TabsDoNotHold` for a tabbed square punch, while `cut_sections`
/// subtracts earlier cuts from `part.union(stock)` per section.
#[test]
fn untouched_empty_stock_keeps_tabs_finding_and_cut_sections_tracks_removals() {
    let part = square(5.0);
    let e = Region::empty();
    let start = Point2::new(-10.0, 0.0);
    let tp = path(5.0 + K, start);
    // cutoff_from = 6 puts the closing move in the main cut.
    let v_eee = job(CutSide::Punch, &tp, start, stock_rows(&part, [e.clone(), e.clone(), e.clone()]), Some(6));
    assert!(matches!(v_eee.findings.as_slice(), [WireFinding::TabsDoNotHold { z, .. }] if (*z - 0.001).abs() < 1e-9), "{v_eee:?}");

    // Partial prior removal on wide stock: upper empty height keeps the part
    // minus the prior cut (empty only inside the prior cut).
    let prior = PriorCut { name: "P1", path: &tp, kerf_offset: K, skim_offsets: &[], side: CutSide::Punch, taper: false, z_span: (0.0, 12.0) };
    let wide = square(15.0);
    let mut wide_secs = stock_rows(&part, [wide.clone(), wide, e.clone()]);
    cut_sections(&mut wide_secs, &[prior], true).expect("cut_sections wide");
    assert!(wide_secs[0].material.as_ref().is_some_and(|m| !m.is_empty()));
    assert!(wide_secs[2].material.as_ref().is_some_and(Region::is_empty));

    // Prior removal that empties thin-rim stock: upper empty height inside z_span is empty too.
    let thin = square(5.2);
    let mut thin_secs = stock_rows(&part, [thin.clone(), thin, e]);
    let prior_thin = PriorCut { name: "P1", path: &tp, kerf_offset: K, skim_offsets: &[], side: CutSide::Punch, taper: false, z_span: (0.0, 12.0) };
    cut_sections(&mut thin_secs, &[prior_thin], true).expect("cut_sections thin");
    assert!(thin_secs.iter().all(|s| s.material.as_ref().is_some_and(Region::is_empty)));
    let v_thin = job(CutSide::Punch, &tp, start, thin_secs, None);
    assert_eq!(v_thin.findings, vec![WireFinding::NothingFreed { z: 0.001 }], "{v_thin:?}");
}

/// Review 6509971314 BLOCKER: on a stepped stock (base at `Z0..Z2`, boss
/// at `X0` up to `Z12`), an earlier cut at `X0` removes only the boss at
/// `X0` and leaves an untouched body at `X25` intact so a tabbed punch at
/// `X25` still refuses with `TabsDoNotHold`.
#[test]
fn stepped_stock_prior_cut_at_x0_keeps_tabs_refusal_at_x25() {
    let base = rect(-40.0, -30.0, 40.0, 30.0);
    let boss_x0 = square(5.2);
    let body_x25 = rect(20.0, -5.0, 30.0, 5.0);
    let start_x0 = Point2::new(-8.0, 0.0);
    let tp_x0 = path_at(0.0, 5.0 + K, start_x0);
    let prior = PriorCut { name: "Punch1", path: &tp_x0, kerf_offset: K, skim_offsets: &[], side: CutSide::Punch, taper: false, z_span: (0.0, 12.0) };
    let mut secs = vec![
        WireSection { z: 0.001, part: body_x25.clone(), stock: Some(base), material: None },
        WireSection { z: 2.001, part: body_x25.clone(), stock: Some(boss_x0.clone()), material: None },
        WireSection { z: 11.999, part: body_x25.clone(), stock: Some(boss_x0), material: None },
    ];
    cut_sections(&mut secs, &[prior], true).expect("cut_sections stepped");
    assert!(secs[1].stock.as_ref().is_some_and(Region::is_empty));
    assert!(secs[1].material.as_ref().is_some_and(|m| !m.is_empty()));
    let start_x25 = Point2::new(17.0, 0.0);
    // Main cut leaves a tab on the left edge (move 5 jumps across Y-1..1),
    // so the base plate at Z0.001 holds it and only Z2.001 frees the piece.
    let p = |x: f64, y: f64| Point3::new(x, y, 0.0);
    let mut b = PathBuilder::new(p(start_x25.x, start_x25.y));
    let (l, r, bot, top) = (25.0 - (5.0 + K), 25.0 + (5.0 + K), -(5.0 + K), 5.0 + K);
    for (x, y) in [(l, 1.0), (l, top), (r, top), (r, bot), (l, bot), (l, -1.0), (l, 1.0), (start_x25.x, start_x25.y)] {
        b.push(MoveKind::Feed, p(x, y), None);
    }
    let tp_x25 = b.finish();
    let v = job(CutSide::Punch, &tp_x25, start_x25, secs, Some(6));
    assert!(
        matches!(v.findings.as_slice(), [WireFinding::TabsDoNotHold { z, at, .. }] if (*z - 2.001).abs() < 1e-9 && (at.x - 25.0).abs() < 1e-3),
        "{v:?}"
    );
}
