//! Law (g), the undercut cutters (#1444): no Z move with the head in or under material, and no neck or holder band through material above the head - the shop rule for T-slot, keyseat and dovetail cutters (enter and leave sideways at depth: general shop practice; cutter forms per Machinery's Handbook) on our own column reading. No vendor source consulted.
//!
//! An undercut head cuts sideways under a roof, so the column over it
//! still holds material after the pass. Two facts follow, and each is a
//! conviction:
//!
//! - **The lift.** A move that changes Z while material stands above the
//!   lowest tip height anywhere under the head's disc drives the head
//!   into that material: up into the roof it just cut under, or down
//!   into stock a side-cutting head cannot plunge
//!   ([`Warning::UndercutLift`]). Feeds and rapids alike: the head does
//!   not cut along Z.
//! - **The bands.** The neck (and the holder above it) cuts nothing. At
//!   every station of every move, material above a band's bottom under
//!   that band's disc is a collision ([`Warning::ShankHit`]): the neck
//!   against the mouth of a slot too narrow for it, the holder against
//!   the stock top.
//!
//! "Material" is read through one question, `top(centre, radius)`: the
//! highest material under a disc. The verifier answers with the stock
//! prism (this path clears no column, `Rest::new`); the operation layer
//! asks again with the stock the program ahead left
//! ([`acquit_undercut_by_prior`]), which is what makes a slot cut earlier
//! for the neck, or a pocket cut earlier for the entry, air. An unknown
//! height is material: the conviction stands.
//!
//! A disc meets the stock prism by an exact disc-polygon test (centre
//! inside, or an edge within the radius). A move is read at stations no
//! further apart than a quarter of the narrowest disc. A move too long to
//! march at that step fails closed (convicted).

use super::dive_proof::CutAhead;
use super::laws::dist2_seg;
use super::probe::Cutter;
use super::rest::Rest;
use super::round_stock::RoundStock;
use super::types::{VerifyContext, Warning};

use crate::cl::{Move, Toolpath};
use crate::geo2d::{Point2, Region};
use crate::stock_sim::Columns;

/// The most stations one move is marched at; past it the move is convicted.
const MAX_STATIONS: usize = 1 << 16;
/// The smallest march step, mm.
const MIN_STEP: f64 = 0.01;

/// The stations of `m`: `(xy, tip z)` along its chords, no further apart
/// than `step`. `None` when the move cannot be marched (fail closed).
fn stations(m: &Move, step: f64, chord_tol: f64) -> Option<Vec<(Point2, f64)>> {
    let chords = m.chords(chord_tol);
    let total: f64 = chords.iter().map(|(a, b)| (b.x - a.x).hypot(b.y - a.y)).sum();
    if !total.is_finite() {
        return None;
    }
    if total <= 0.0 {
        return Some(vec![(Point2::new(m.from.x, m.from.y), m.from.z.min(m.to.z))]);
    }
    if total / step > MAX_STATIONS as f64 {
        return None;
    }
    let dz = m.to.z - m.from.z;
    let mut out = Vec::new();
    let mut run = 0.0;
    for (a, b) in chords {
        let len = (b.x - a.x).hypot(b.y - a.y);
        let n = ((len / step).ceil() as usize).max(1);
        for k in 0..=n {
            let t = k as f64 / n as f64;
            let z = m.from.z + dz * ((run + len * t) / total);
            out.push((Point2::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t), z));
        }
        run += len;
    }
    Some(out)
}

/// Every conviction of the module law on `path`, read through `standing(centre, radius, limit)`.
fn convictions(path: &Toolpath, cutter: &Cutter, z_tol: f64, chord_tol: f64, standing: &dyn Fn(Point2, f64, f64) -> bool) -> Vec<Warning> {
    let ok = |v: f64| v.is_finite() && v > 0.0;
    let bands: Vec<(f64, f64, f64)> = cutter
        .shank_bands()
        .into_iter()
        .chain(cutter.holder_bands())
        .filter(|&(above, r, len)| above.is_finite() && ok(r) && ok(len))
        .collect();
    let head_r = cutter.radius;
    let narrowest = bands.iter().map(|b| b.1).fold(head_r, f64::min);
    let step = (narrowest * 0.25).max(MIN_STEP);
    let mut out = Vec::new();
    for (i, m) in path.moves.iter().enumerate() {
        if !m.is_finite() {
            continue; // the NonFinite law owns it
        }
        let Some(st) = stations(m, step, chord_tol) else {
            out.push(Warning::UndercutLift { at: i });
            continue;
        };
        let low = m.from.z.min(m.to.z);
        let z_moves = (m.to.z - m.from.z).abs() > z_tol;
        if z_moves && st.iter().any(|&(c, _)| standing(c, head_r, low + z_tol)) {
            out.push(Warning::UndercutLift { at: i });
        }
        let band_hit = st.iter().any(|&(c, z)| bands.iter().any(|&(above, r, _)| standing(c, r, z + above + z_tol)));
        if band_hit {
            out.push(Warning::ShankHit { at: i, part: false, point: None, short_mm: 0.0 });
        }
    }
    out
}

/// Whether the closed disc `(c, r)` meets `region`: its centre is inside,
/// or a boundary edge lies within `r` of it. Exact for a polygon region,
/// so a stock corner that enters the disc between samples is still read
/// (#1444 review). A disc that is not finite meets it (fail closed).
fn disc_meets(region: &Region, c: Point2, r: f64) -> bool {
    if !(c.x.is_finite() && c.y.is_finite() && r.is_finite()) {
        return true;
    }
    if region.contains(c) {
        return true;
    }
    let r2 = r.max(0.0) * r.max(0.0);
    region.loops().iter().any(|l| {
        let p = l.points();
        p.iter().zip(p.iter().cycle().skip(1)).any(|(&a, &b)| dist2_seg(c, a, b) <= r2)
    })
}

/// Law (g) against the stock prism (and the true circle of an upright round
/// stock, #10265): a disc that reaches the stock's footprint has the stock
/// top over it.
pub(super) fn undercut_law(path: &Toolpath, cx: &VerifyContext, rest: &Rest, cutter: &Cutter, warns: &mut Vec<Warning>) {
    let stock = rest.cx().stock.unwrap_or(rest.cx().region);
    let round = RoundStock::of(cx);
    let standing = |c: Point2, r: f64, limit: f64| {
        let hit = round.map_or_else(|| disc_meets(stock, c, r), |rd| rd.disc_meets(c, r));
        hit && (cx.stock_top_z.is_nan() || cx.stock_top_z > limit)
    };
    for w in convictions(path, cutter, cx.z_tol, cx.gouge_tol, &standing) {
        if !warns.contains(&w) {
            warns.push(w);
        }
    }
}

/// `warns` without the undercut law's convictions that the stock the
/// program ahead left makes safe: the law is read again with `prior`'s
/// columns as the material (the highest column a disc covers), and a
/// lift or a band conviction stays only while that reading convicts the
/// same move. A disc that covers no column, or a height that is not a
/// number, is unknown - the conviction stands. Convictions of any other
/// law are untouched; the caller runs this for an undercut path only
/// (`Mode::Undercut`, where the band law is this law's alone).
pub fn acquit_undercut_by_prior(path: &Toolpath, cutter: &Cutter, prior: &Columns<'_>, z_tol: f64, chord_tol: f64, warns: &mut Vec<Warning>) {
    acquit_undercut_with_proof(path, None, cutter, prior, None, z_tol, chord_tol, warns);
}

/// Like [`acquit_undercut_by_prior`], plus the true-circle sliver and
/// cut-ahead proof of #10265 when judging beside an upright round stock.
#[allow(clippy::too_many_arguments)]
pub fn acquit_undercut_with_proof(
    path: &Toolpath,
    cx: Option<&VerifyContext<'_>>,
    cutter: &Cutter,
    prior: &Columns<'_>,
    cut_ahead: Option<&CutAhead<'_>>,
    z_tol: f64,
    chord_tol: f64,
    warns: &mut Vec<Warning>,
) {
    let ours = |w: &Warning| matches!(w, Warning::UndercutLift { .. } | Warning::ShankHit { part: false, .. });
    if !warns.iter().any(ours) {
        return;
    }
    let round = cx.and_then(RoundStock::of);
    let standing = |c: Point2, r: f64, limit: f64| {
        let t = prior_top(prior, c, r);
        if t.is_nan() || t > limit {
            return true;
        }
        if cx.is_none_or(|c| c.stock_top_z.is_nan() || c.stock_top_z > limit)
            && let Some(rd) = round
            && rd.disc_meets(c, r)
        {
            return !cut_ahead.is_some_and(|prove| prove(c, r, limit));
        }
        false
    };
    let still = convictions(path, cutter, z_tol, chord_tol, &standing);
    warns.retain(|w| !ours(w) || still.contains(w));
}

/// The highest material `dex` holds under the disc `(q, r)`: every
/// column whose centre lies in the disc, and `q`'s own. Cells off the
/// grid are outside the stock - air ([`super::prior::acquit_by_prior`]'s
/// reading) - so a disc that covers no column has nothing over it
/// (`NEG_INFINITY`). A height that is not a number, or a disc that is
/// not finite, is unknown (`NAN`): the caller's conviction stands.
fn prior_top(dex: &Columns<'_>, q: Point2, r: f64) -> f64 {
    let cell = dex.cell();
    if !(r.is_finite() && r >= 0.0 && cell > 0.0 && q.x.is_finite() && q.y.is_finite()) {
        return f64::NAN;
    }
    let o = dex.origin();
    let rr = r + cell * 0.5;
    let lo = |v: f64, o: f64| ((v - rr - o) / cell).floor().max(0.0) as usize;
    let hi = |v: f64, o: f64, n: usize| (((v + rr - o) / cell).ceil().max(0.0) as usize).min(n);
    let mut top = f64::NEG_INFINITY;
    let mut read = |ix: usize, iy: usize| {
        let z = dex.top_at(ix, iy);
        top = if z.is_nan() || top.is_nan() { f64::NAN } else { top.max(z) };
    };
    if let Some((ix, iy)) = dex.col(q) {
        read(ix, iy);
    }
    for iy in lo(q.y, o.y)..hi(q.y, o.y, dex.ny()) {
        for ix in lo(q.x, o.x)..hi(q.x, o.x, dex.nx()) {
            let c = dex.center(ix, iy);
            if (c.x - q.x).hypot(c.y - q.y) <= r {
                read(ix, iy);
            }
        }
    }
    top
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cl::MoveKind;
    use crate::geo2d::Loop;
    use crate::geometry::Point3;
    use crate::tools::ToolKind;

    #[test]
    fn undercut_law_names_partial_disc_overlap_and_clears_beside_block() {
        let block = Region::new(vec![Loop::new(vec![
            Point2::new(-50.0, -30.0),
            Point2::new(50.0, -30.0),
            Point2::new(50.0, 30.0),
            Point2::new(-50.0, 30.0),
        ]).unwrap()]).unwrap();
        let tool = camcraft_tools::undercut::cutter(ToolKind::TSlot, 20.0, 6.0, 10.0, 30.0, 0.0);
        let geom = tool.geom();
        let cutter = Cutter::of(&tool);
        let judge = |x: f64, kind: MoveKind, from_z: f64, to_z: f64| {
            let m = Move::new(kind, Point3::new(x, 0.0, from_z), Point3::new(x, 0.0, to_z), (kind != MoveKind::Rapid).then_some(60.0));
            let path = Toolpath::new(vec![m]);
            let cx = VerifyContext {
                region: &block,
                stock: Some(&block),
                tool: &geom,
                cutter: Some(cutter),
                mode: super::super::types::Mode::Undercut,
                stock_top_z: 20.0,
                clearance_z: 30.0,
                gouge_tol: 0.01,
                z_tol: 1e-3,
                ..Default::default()
            };
            let rest = Rest::new(&path, &cx, 0.01, &[]);
            let mut warns = Vec::new();
            undercut_law(&path, &cx, &rest, &cutter, &mut warns);
            warns
        };
        // Centre at X -55 is outside the block (-50..50), with 5 mm of its 10 mm head disc over it.
        assert_eq!(judge(-55.0, MoveKind::Rapid, 30.0, 18.0), vec![Warning::UndercutLift { at: 0 }]);
        assert_eq!(judge(-55.0, MoveKind::Plunge, 25.0, 14.0), vec![Warning::UndercutLift { at: 0 }]);
        // Centre at X -65 keeps the 10 mm head disc 5 mm beside the block.
        assert!(judge(-65.0, MoveKind::Rapid, 30.0, 18.0).is_empty());
        assert!(judge(-65.0, MoveKind::Plunge, 25.0, 14.0).is_empty());
    }

    #[test]
    fn undercut_law_reads_true_circle_of_upright_round_stock() {
        let ring = |radius: f64| {
            let pts = (0..32)
                .map(|k| {
                    let (s, c) = (std::f64::consts::TAU * k as f64 / 32.0).sin_cos();
                    Point2::new(radius * c, radius * s)
                })
                .collect();
            Region::new(vec![Loop::new(pts).unwrap()]).unwrap()
        };
        let tool = camcraft_tools::undercut::cutter(ToolKind::TSlot, 20.0, 6.0, 10.0, 30.0, 0.0);
        let geom = tool.geom();
        let cutter = Cutter::of(&tool);
        let mid = std::f64::consts::PI / 32.0;
        let (s, c) = mid.sin_cos();
        for (radius, deep) in [(50.0, 0.2), (150.0, 0.7)] {
            let poly = ring(radius);
            let judge = |d: f64, analytic_stock: bool| {
                let far = radius + 10.0 - d;
                let x = c * far;
                let y = s * far;
                let m = Move::new(MoveKind::Plunge, Point3::new(x, y, 25.0), Point3::new(x, y, 14.0), Some(60.0));
                let path = Toolpath::new(vec![m]);
                let cx = VerifyContext {
                    region: &poly,
                    stock: Some(&poly),
                    analytic_stock,
                    tool: &geom,
                    cutter: Some(cutter),
                    mode: super::super::types::Mode::Undercut,
                    stock_top_z: 20.0,
                    clearance_z: 30.0,
                    gouge_tol: 0.01,
                    z_tol: 1e-3,
                    ..Default::default()
                };
                let rest = Rest::new(&path, &cx, 0.01, &[]);
                let mut warns = Vec::new();
                undercut_law(&path, &cx, &rest, &cutter, &mut warns);
                warns
            };
            assert_eq!(
                judge(deep, true),
                vec![Warning::UndercutLift { at: 0 }],
                "radius {radius}, {deep} mm inside true circle (outside 32-gon) must convict"
            );
            assert!(
                judge(-0.3, true).is_empty(),
                "radius {radius}, 0.3 mm outside true circle must clear"
            );
            assert!(
                judge(deep, false).is_empty(),
                "radius {radius}, non-analytic polygon stays exact"
            );
        }
    }

    #[test]
    fn acquit_undercut_with_proof_checks_sliver_and_stock_top() {
        let pts = (0..32)
            .map(|k| {
                let (s, c) = (std::f64::consts::TAU * k as f64 / 32.0).sin_cos();
                Point2::new(50.0 * c, 50.0 * s)
            })
            .collect();
        let poly = Region::new(vec![Loop::new(pts).unwrap()]).unwrap();
        let inner = crate::geometry::cube(Point3::new(-40.0, -40.0, 0.0), Point3::new(40.0, 40.0, 20.0));
        let dex = crate::stock_sim::Dexel::from_facets(&inner.facets, 2.0).expect("dexel");
        let cols = Columns::of_grid(&dex);
        let tool = camcraft_tools::undercut::cutter(ToolKind::TSlot, 20.0, 6.0, 10.0, 30.0, 0.0);
        let geom = tool.geom();
        let cutter = Cutter::of(&tool);
        let cx = VerifyContext {
            region: &poly,
            stock: Some(&poly),
            analytic_stock: true,
            tool: &geom,
            cutter: Some(cutter),
            mode: super::super::types::Mode::Undercut,
            stock_top_z: 20.0,
            clearance_z: 30.0,
            gouge_tol: 0.01,
            z_tol: 1e-3,
            ..Default::default()
        };
        let (s, c) = (std::f64::consts::PI / 32.0).sin_cos();
        let (hx, hy) = (c * 59.95, s * 59.95);
        let plunge = Toolpath::new(vec![Move::new(MoveKind::Plunge, Point3::new(hx, hy, 25.0), Point3::new(hx, hy, 14.0), Some(60.0))]);
        let run = |path: &Toolpath, init: Vec<Warning>, cut: Option<&CutAhead<'_>>| {
            let mut w = init;
            acquit_undercut_with_proof(path, Some(&cx), &cutter, &cols, cut, cx.z_tol, cx.gouge_tol, &mut w);
            w
        };
        // Sliver disc where prior_top is air (-inf): fails closed when cut_ahead is None or false, acquits on true.
        let deny: &CutAhead<'_> = &|_, _, _| false;
        let allow: &CutAhead<'_> = &|_, _, _| true;
        let lift = vec![Warning::UndercutLift { at: 0 }];
        assert_eq!(run(&plunge, lift.clone(), None), lift);
        assert_eq!(run(&plunge, lift.clone(), Some(deny)), lift);
        assert!(run(&plunge, lift.clone(), Some(allow)).is_empty());
        let (nx, ny) = (c * 54.85, s * 54.85);
        let neck_pass = Toolpath::new(vec![Move::new(MoveKind::Feed, Point3::new(nx, ny, 12.0), Point3::new(nx, ny, 12.0), Some(120.0))]);
        let shank = vec![Warning::ShankHit { at: 0, part: false, point: None, short_mm: 0.0 }];
        assert_eq!(run(&neck_pass, shank.clone(), None), shank);
        assert_eq!(run(&neck_pass, shank.clone(), Some(deny)), shank);
        assert!(run(&neck_pass, shank, Some(allow)).is_empty());
        // Moves strictly above stock_top_z = 20.0 never invoke cut_ahead and acquit even with None.
        let above = Toolpath::new(vec![Move::new(MoveKind::Plunge, Point3::new(hx, hy, 35.0), Point3::new(hx, hy, 25.0), Some(60.0))]);
        let calls = std::cell::Cell::new(0usize);
        let spy: &CutAhead<'_> = &|_, _, _| {
            calls.set(calls.get() + 1);
            false
        };
        assert!(run(&above, lift.clone(), None).is_empty());
        assert!(run(&above, lift, Some(spy)).is_empty());
        assert_eq!(calls.get(), 0, "moves strictly above stock_top_z must not query cut_ahead");
    }
}
