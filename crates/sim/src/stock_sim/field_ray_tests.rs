//! The pin of `vertical_entry`'s early end: it answers what the whole
//! search answers, bit for bit, on rays that miss, graze and enter.
//! Provenance: our own fixtures.

use super::super::field_arc::arc_sweeps;
use super::super::field_cut::SdfTool;
use super::super::field_solid::tool_kind;
use super::*;
use crate::cl::{ArcMove, Move, MoveKind};
use crate::geo2d::Point2;

fn p(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

/// `vertical_entry` as it stood before the early end: the whole golden
/// section, a read at its minimum, then the bisection.
fn whole_search(ax: [f64; 3], sw: &Sweep, q: Point3, cell: f64) -> f64 {
    const PHI: f64 = 0.6180339887498949;
    let g = |t: f64| sw.dist(ax, p(q.x, q.y, q.z + t));
    if g(0.0) < 0.0 {
        return 0.0;
    }
    if let Some(u) = flat_floor_entry(ax, sw, q, cell) {
        return u;
    }
    let (mut lo, mut hi) = (0.0f64, cell);
    let mut c = hi - PHI * (hi - lo);
    let mut d = lo + PHI * (hi - lo);
    let (mut fc, mut fd) = (g(c), g(d));
    for _ in 0..32 {
        if fc < fd {
            hi = d;
            d = c;
            fd = fc;
            c = hi - PHI * (hi - lo);
            fc = g(c);
        } else {
            lo = c;
            c = d;
            fc = fd;
            d = lo + PHI * (hi - lo);
            fd = g(d);
        }
    }
    let t_min = if fc <= fd { c } else { d };
    if g(t_min) >= 0.0 {
        return f64::NAN;
    }
    let (mut inside, mut outside) = (t_min, 0.0f64);
    for _ in 0..ROOT_ITERS {
        let mid = (inside + outside) * 0.5;
        if g(mid) < 0.0 {
            inside = mid;
        } else {
            outside = mid;
        }
    }
    inside
}

/// Reads `sw` both ways on a slice of rays from well clear to well
/// inside, then walks beside each row's edge between a miss and an entry
/// down to 1e-9 mm, where a wrong early end would show. The counts:
/// entries above the centre, misses.
fn compare(label: &str, ax: [f64; 3], sw: &Sweep, at: Point3) -> (usize, usize) {
    const CELL: f64 = 0.25;
    let (mut met, mut missed) = (0, 0);
    let mut read = |q: Point3| {
        let (got, want) = (vertical_entry(ax, sw, q, CELL), whole_search(ax, sw, q, CELL));
        // One NaN is as good as another: the layer reads only `is_nan`.
        assert!(got.to_bits() == want.to_bits() || (got.is_nan() && want.is_nan()), "{label} at {q:?}: {got:e} vs {want:e}");
        if want.is_nan() { missed += 1 } else if want > 0.0 { met += 1 }
        want.is_nan()
    };
    for k in 0..14 {
        let z = at.z - 0.9 + 0.31 * f64::from(k);
        let (mut clear, mut inside) = (8.0, 0.0);
        for i in 0..14 {
            let x = 0.61 * f64::from(i);
            if !read(p(at.x + x, at.y + 0.13, z)) {
                inside = f64::max(inside, x);
            }
        }
        for _ in 0..30 {
            let mid = 0.5 * (clear + inside);
            if read(p(at.x + mid, at.y + 0.13, z)) { clear = mid } else { inside = mid }
        }
    }
    (met, missed)
}

#[test]
fn the_early_end_answers_what_the_whole_search_answers() {
    let n = 1.0f64.hypot(0.3);
    let (up, lean) = ([0.0, 0.0, 1.0], [0.3 / n, 0.0, 1.0 / n]);
    let tools = [
        ("ball", SdfTool::Ball { r: 3.0 }),
        ("shanked", SdfTool::Shanked { r: 3.0, shank: 30.0 }),
        ("flat", SdfTool::Flat { r: 3.0, flank: 30.0 }),
        ("taper", SdfTool::Taper { r: 3.0, cot: 1.0 }),
        ("drill", SdfTool::Drill { r: 3.0, cot: 0.6, flank: 30.0 }),
        ("bull", SdfTool::BullNose { r: 3.0, corner: 1.0, flank: 30.0 }),
        ("dove", SdfTool::Dovetail { r: 3.0, cot: 0.5, corner: 0.4, flank: 4.0 }),
    ];
    // Level, ramped, plunged, almost plunged and no travel.
    let ends = [p(4.0, 1.0, 0.0), p(2.0, 1.0, -1.5), p(0.0, 0.0, -2.0), p(1e-9, 0.0, -2.0), p(0.0, 0.0, 0.0)];
    let (mut met, mut missed) = (0, 0);
    for (name, tool) in &tools {
        let kind = tool_kind(tool).expect("a good tool");
        let mut add = |(m, n): (usize, usize)| (met, missed) = (met + m, missed + n);
        for to in ends {
            for ax in [up, lean] {
                let sw = super::super::field_cut::chord_sweep(&kind, ax, p(0.0, 0.0, 0.0), to).expect("a sweep");
                add(compare(&format!("{name} to {to:?} on {ax:?}"), ax, &sw, to));
            }
        }
        // An arc, level (ends early) and helical (must not).
        for dz in [0.0, -1.0] {
            let arc = ArcMove::xy(Point2::new(0.0, 0.0), true);
            let m = Move { rotary: None, kind: MoveKind::Feed, from: p(4.0, 0.0, 0.0), to: p(0.0, 4.0, dz), feed: Some(300.0), arc: Some(arc), axis: None };
            for sw in arc_sweeps(&m, arc, &kind, 0.05).expect("an arc") {
                add(compare(&format!("{name} on an arc, dz {dz}"), up, &sw, sw.path().0));
            }
        }
    }
    assert!(met > 1_000 && missed > 10_000, "both answers are asked for: {met} met, {missed} missed");
}

/// Where the early end may act: a wall a tenth of a cell beside the ray
/// is past the bound, so its search ends on the first reads. A helical
/// arc is not convex up the ray: its search never ends early.
#[test]
fn a_wall_beside_the_ray_is_past_the_bound_and_a_helix_never_is() {
    let wall = Sweep::Revolve { a: p(0.0, 0.0, 0.0), b: p(4.0, 0.0, 0.0), kind: RevKind::Flat { r: 3.0, flank: 30.0 } };
    let clear = clear_over(&wall, p(2.0, 3.025, 5.0), 0.25);
    assert!(clear > 0.0 && clear < 0.025, "a wall 0.025 mm away ends the search: bound {clear}");
    let arc = ArcMove::xy(Point2::new(0.0, 0.0), true);
    let m = Move { rotary: None, kind: MoveKind::Feed, from: p(4.0, 0.0, 0.0), to: p(0.0, 4.0, -1.0), feed: Some(300.0), arc: Some(arc), axis: None };
    let kind = tool_kind(&SdfTool::Flat { r: 3.0, flank: 30.0 }).expect("a good tool");
    for sw in arc_sweeps(&m, arc, &kind, 0.05).expect("an arc") {
        assert_eq!(clear_over(&sw, p(9.0, 0.0, 0.0), 0.25), f64::INFINITY, "a helix is not convex up the ray");
    }
}
