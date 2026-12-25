//! #8510 follow-up: untouched stock sections that are empty (a part taller
//! than its stock, or no earlier cut at that height) keep `part.union(stock)`
//! so `judge` preserves `main`'s findings; `cut_sections` sets `stock_cut`
//! only where an earlier cut removed material (or emptied stock within its
//! `z_span`).
//! Provenance: our own fixtures matching PR #8585 review probes.

use super::*;
use crate::cl::{MoveKind, PathBuilder};
use crate::geo2d::Loop;
use crate::geometry::Point3;

const K: f64 = 0.2;
const ZS: [f64; 3] = [0.001, 6.0, 11.999];

fn square_loop(h: f64) -> Loop {
    Loop::new(vec![Point2::new(-h, -h), Point2::new(h, -h), Point2::new(h, h), Point2::new(-h, h)]).expect("loop")
}

fn square(h: f64) -> Region {
    Region::new(vec![square_loop(h)]).expect("region")
}

fn path(h: f64, start: Point2) -> Toolpath {
    let p = |x: f64, y: f64| Point3::new(x, y, 0.0);
    let mut b = PathBuilder::new(p(start.x, start.y));
    for (x, y) in [(-h, 0.0), (-h, -h), (h, -h), (h, h), (-h, h), (-h, 0.0), (start.x, start.y)] {
        b.push(MoveKind::Feed, p(x, y), None);
    }
    b.finish()
}

fn stock_rows(part: &Region, stocks: [Region; 3], stock_cut: bool) -> Vec<WireSection> {
    ZS.into_iter().zip(stocks).map(|(z, s)| WireSection { z, part: part.clone(), stock: Some(s), stock_cut }).collect()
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
        let v = job(CutSide::Die, &tp, start, stock_rows(&plate, stocks, false), None);
        assert_eq!(v.findings, vec![WireFinding::NothingFreed { z: expect_z }], "{label}: {v:?}");
    }
}

/// Untouched empty stock (`EEE`, `stock_cut: false`) keeps `main`'s
/// `TabsDoNotHold` for a tabbed square punch, while `cut_sections` marks
/// heights where a prior cut actually removed material (or emptied stock
/// within its `z_span`).
#[test]
fn untouched_empty_stock_keeps_tabs_finding_and_cut_sections_tracks_removals() {
    let part = square(5.0);
    let e = Region::empty();
    let start = Point2::new(-10.0, 0.0);
    let tp = path(5.0 + K, start);
    // cutoff_from = 6 puts the closing move in the main cut.
    let v_eee = job(CutSide::Punch, &tp, start, stock_rows(&part, [e.clone(), e.clone(), e.clone()], false), Some(6));
    assert!(matches!(v_eee.findings.as_slice(), [WireFinding::TabsDoNotHold { z, .. }] if (*z - 0.001).abs() < 1e-9), "{v_eee:?}");

    // Partial prior removal on wide stock: upper empty height stays untouched.
    let prior = PriorCut { name: "P1", path: &tp, kerf_offset: K, skim_offsets: &[], side: CutSide::Punch, taper: false, z_span: (0.0, 12.0) };
    let wide = square(15.0);
    let mut wide_secs = stock_rows(&part, [wide.clone(), wide, e.clone()], false);
    cut_sections(&mut wide_secs, &[prior], true).expect("cut_sections wide");
    assert_eq!(wide_secs.iter().map(|s| s.stock_cut).collect::<Vec<_>>(), vec![true, true, false]);

    // Prior removal that empties thin-rim stock: upper empty height inside z_span is marked cut.
    let thin = square(5.2);
    let mut thin_secs = stock_rows(&part, [thin.clone(), thin, e], false);
    let prior_thin = PriorCut { name: "P1", path: &tp, kerf_offset: K, skim_offsets: &[], side: CutSide::Punch, taper: false, z_span: (0.0, 12.0) };
    cut_sections(&mut thin_secs, &[prior_thin], true).expect("cut_sections thin");
    assert_eq!(thin_secs.iter().map(|s| s.stock_cut).collect::<Vec<_>>(), vec![true, true, true]);
    let v_thin = job(CutSide::Punch, &tp, start, thin_secs, None);
    assert_eq!(v_thin.findings, vec![WireFinding::NothingFreed { z: 0.001 }], "{v_thin:?}");
}
