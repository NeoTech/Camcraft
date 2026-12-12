//! The pass family of Rotary Guided (#6461): the stations of one pass
//! and the azimuth offsets of all of them.
//!
//! A station at `(v, theta)` seeds its radius from the radial drop's
//! own touch (`RadialDrop::centre_radius`, #2772) and pushes the ball
//! out along its radial until every facet keeps the ball radius plus
//! the chord margin (`rotary_flow_pass::ball_center`). A station whose
//! radial meets no facet within the ball radius is AIR.
//!
//! The offsets: pass `k` is `theta = phi(v) + theta_k`. The stepover
//! is measured on the pushed-out ball centres, not on the developed
//! cylinder: from pass `k`, the next offset is the largest one before
//! which every offset's centres stand at most `step` from pass `k`'s
//! centres, measured normal to pass `k`, at EVERY station (where the
//! ground folds concavely across the passes, the flat-ground gap of
//! the cusp they leave on the part, `rotary_guided_ridge`). A scan
//! goes out in spans whose centres bend no more than the chord margin
//! off their chords, then a safeguarded secant search runs inside the
//! first bracket.
//! On a flank the offsets close up; on a body of revolution they
//! reduce to the uniform
//! `2 pi / N`: the greedy count `N` sets the division, and the uniform
//! division by `N` (or `N + 1`) is kept when it meets the stepover at
//! every station. Each row the family takes is guarded at once
//! (`rotary_guided_pass::guard_row`). A spacing that cannot advance
//! past the chord tolerance is a wall across the passes, refused by
//! name.
//!
//! Provenance: ball-centre (CL-surface) stepover control of
//! iso-scallop finishing from public CAM literature; the adaptive
//! scan (the chord walk's midpoint test) and the secant search are
//! textbook numerics. Our own composition. No vendor
//! material consulted.

use crate::geometry::{Point3, Triangle};
use crate::machining2d::GenError;

use super::axis::Axis;
use super::radial_drop::RadialDrop;
use super::rotary_flow_frame::{cyl_of, station, turn_radius};
use super::rotary_flow_pass::{PUSH_CAP, PushFail, ball_center, boxes_of};
use super::rotary_flow_unwrap::{Basis, TAU};
use super::rotary_guided_pass::{guard_row, touch_reach};
use super::rotary_guided_ridge::gap;
use super::rotary_guided_twist::{KIND, Twist};

/// One pass's centres at the grid stations; `None` is air.
pub(super) type Row = Vec<Option<Point3>>;

/// The facets near one axial bin, with their boxes: the push-out and
/// the contact guard read only these (a facet farther along the axis
/// than the touch band, `touch_reach`, cannot touch a ball on
/// that station's radial).
struct Bin {
    facets: Vec<Triangle>,
    boxes: Vec<[f64; 6]>,
}

/// The station oracle of one program.
pub(super) struct Field<'a> {
    pub ax: &'a Axis,
    pub basis: &'a Basis,
    pub drop: &'a RadialDrop,
    pub twist: &'a Twist,
    pub r: f64,
    /// The chord margin every centre keeps past the ball radius.
    pub margin: f64,
    /// The axial grid stations, ascending, ends included.
    pub grid: Vec<f64>,
    bins: Vec<Bin>,
    lo: f64,
    width: f64,
}

impl<'a> Field<'a> {
    #[allow(clippy::too_many_arguments)] // one oracle's flat read
    pub(super) fn new(
        ax: &'a Axis,
        basis: &'a Basis,
        facets: &[Triangle],
        drop: &'a RadialDrop,
        twist: &'a Twist,
        r: f64,
        margin: f64,
        grid: Vec<f64>,
    ) -> Self {
        let (lo, hi) = (grid.first().copied().unwrap_or(0.0), grid.last().copied().unwrap_or(0.0));
        let width = r.max(1e-6);
        let n = (((hi - lo) / width).ceil().max(1.0) as usize).min(4096);
        let width = ((hi - lo) / n as f64).max(1e-9);
        // The guard's touch band, the widest any reader reads.
        let reach = touch_reach(r, margin) + 1e-6;
        let along = |q: Point3| (q - ax.origin).dot(ax.dir);
        let mut bins: Vec<Bin> = (0..n).map(|_| Bin { facets: Vec::new(), boxes: Vec::new() }).collect();
        for f in facets {
            let s = [along(f.a), along(f.b), along(f.c)];
            let (a, b) = (s[0].min(s[1]).min(s[2]) - reach, s[0].max(s[1]).max(s[2]) + reach);
            for (i, bin) in bins.iter_mut().enumerate() {
                let (b0, b1) = (lo + width * i as f64, lo + width * (i + 1) as f64);
                if b >= b0 && a <= b1 {
                    bin.facets.push(*f);
                }
            }
        }
        for bin in &mut bins {
            bin.boxes = boxes_of(&bin.facets);
        }
        Field { ax, basis, drop, twist, r, margin, grid, bins, lo, width }
    }

    fn bin(&self, v: f64) -> Option<&Bin> {
        let k = ((v - self.lo) / self.width).floor();
        let k = if k.is_finite() && k > 0.0 { k as usize } else { 0 };
        self.bins.get(k.min(self.bins.len().saturating_sub(1)))
    }

    /// The pushed-out ball centre at `(v, th)`, or `None` in air.
    /// Refused by name where the push-out cannot clear the part, or
    /// where the ball would cross the rotation axis.
    pub(super) fn ball(&self, v: f64, th: f64) -> Result<Option<Point3>, GenError> {
        let Some(touch) = self.drop.centre_radius(v, th) else {
            return Ok(None);
        };
        let (b, r) = (self.basis, self.r);
        let spot = station(self.ax, b, th, v, touch.max(0.0));
        if !(touch.is_finite() && turn_radius(b, touch) > r) {
            return Err(GenError::invalid_at(
                format!(
                    "{KIND}: the ball would cross the rotation axis at axial station {v:.3} mm - \
                     the part is thinner than the ball there; use a smaller ball"
                ),
                spot,
            ));
        }
        let Some(bin) = self.bin(v) else {
            return Ok(None);
        };
        ball_center(self.ax, b, &bin.facets, &bin.boxes, th, v, touch, r, self.margin, Some(touch))
            .map(Some)
            .map_err(|why| {
                let msg = match why {
                    PushFail::Blocked | PushFail::Precision => format!(
                        "{KIND}: the ball cannot clear the part within {PUSH_CAP} radii of its \
                         touch at axial station {v:.3} mm - the ground is narrower than the tool \
                         there; use a smaller ball"
                    ),
                    PushFail::OutOfReach => format!(
                        "{KIND}: the {:.3} mm lateral shift puts the ball beside the part at axial \
                         station {v:.3} mm - the part's {touch:.3} mm radius plus the {r:.3} mm \
                         ball does not reach it; lower the lateral shift",
                        b.shift
                    ),
                };
                GenError::invalid_at(msg, spot)
            })
    }

    /// The facets near station `v` (the contact read).
    pub(super) fn near(&self, v: f64) -> (&[Triangle], &[[f64; 6]]) {
        self.bin(v).map_or((&[], &[]), |b| (&b.facets[..], &b.boxes[..]))
    }

    /// Pass `off`'s centres at every grid station.
    pub(super) fn row(&self, off: f64) -> Result<Row, GenError> {
        self.grid.iter().map(|&v| self.ball(v, self.twist.phi(v) + off)).collect()
    }

    /// The radial component of a centre about the axis.
    pub(super) fn rho(&self, c: Point3) -> f64 {
        cyl_of(self.ax, self.basis, c).2.unwrap_or(0.0)
    }
}

/// The family: each pass's offset and grid row, and whether the
/// offsets are the uniform division of the turn.
pub(super) struct Family {
    pub offs: Vec<f64>,
    pub rows: Vec<Row>,
    pub uniform: bool,
}

/// The family that holds `step` between neighbouring passes at every
/// station, refused by name above `cap` passes or at a wall across the
/// passes.
pub(super) fn family(f: &Field<'_>, step: f64, cap: usize) -> Result<Family, GenError> {
    let too_many = |n: usize| {
        GenError::Invalid(format!(
            "{KIND}: the {step:.3} mm stepover asks for more than {cap} passes around the part \
             ({n} so far) - raise the stepover or the tolerance, or state a larger pass cap"
        ))
    };
    let mut offs = vec![0.0];
    let mut rows = vec![f.row(0.0)?];
    guard_row(f, &rows[0], 1)?;
    loop {
        let k = rows.len() - 1;
        let (a, th) = (&rows[k], offs[k]);
        let rest = TAU - th;
        let reach = reach_of(f, a);
        let floor = (f.margin / reach).min(rest);
        let (dx, row) = advance(f, a, th, rest, step, reach)?;
        if dx < floor {
            let probe = f.row(th + floor)?;
            let (_, j) = gap(f, a, &probe);
            let v = f.grid.get(j).copied().unwrap_or(0.0);
            let h = match (a.get(j).copied().flatten(), probe.get(j).copied().flatten()) {
                (Some(p), Some(q)) => (f.rho(q) - f.rho(p)).abs(),
                _ => 0.0,
            };
            let at = a.get(j).copied().flatten().unwrap_or(f.ax.origin);
            return Err(GenError::invalid_at(
                format!(
                    "{KIND}: the passes cannot keep the {step:.3} mm stepover after pass {} - at \
                     axial station {v:.3} mm the ground steps {h:.3} mm between neighbouring \
                     passes, a wall the radial ball cannot finish; pick an area without radial \
                     walls, or finish the walls with another operation",
                    k + 1
                ),
                at,
            ));
        }
        // The search reached the turn's end: pass 1 one turn on is the
        // next pass, within the stepover - the family closes.
        if th + dx >= TAU - 1e-12 {
            break;
        }
        if rows.len() >= cap {
            return Err(too_many(rows.len() + 1));
        }
        guard_row(f, &row, k + 2)?;
        offs.push(th + dx);
        rows.push(row);
    }
    // The uniform division: kept when it holds the stepover at every
    // station, between each pass and every offset up to the next, read
    // at the scan's resolution (always on a body of revolution, where
    // every gap is one function of the offset step).
    for n in [offs.len(), offs.len() + 1] {
        if n > cap {
            break;
        }
        let u: Vec<f64> = (0..n).map(|k| TAU * k as f64 / n as f64).collect();
        let urows = u.iter().map(|&o| f.row(o)).collect::<Result<Vec<Row>, _>>()?;
        let hold = |ok: bool, k: usize| -> Result<bool, GenError> {
            Ok(ok && holds(f, &urows[k], u[k], TAU / n as f64, step * (1.0 + 1e-9))?)
        };
        if (0..n).try_fold(true, hold)? {
            for (k, row) in urows.iter().enumerate() {
                guard_row(f, row, k + 1)?;
            }
            return Ok(Family { offs: u, rows: urows, uniform: true });
        }
    }
    Ok(Family { offs, rows, uniform: false })
}

/// The offset scan's resolution: between two scan samples no centre
/// of the pass moves farther than this fraction of the stepover.
const SCAN: f64 = 0.25;

/// What a scan out from pass `a` found: the last offset step whose
/// gap was measured within `step` (with that gap and row), and the
/// first step past it whose gap was not, when one was met.
struct Scan {
    lo: f64,
    glo: f64,
    lo_row: Row,
    hi: Option<(f64, f64)>,
}

/// How far the centres of `m` stand from the chords between `a` and
/// `b` (the farthest station), and the farthest any centre moves from
/// `a` to `b` (stations solid in all three).
fn bend(a: &Row, m: &Row, b: &Row) -> (f64, f64) {
    let (mut off, mut far) = (0.0f64, 0.0f64);
    for ((p, q), c) in a.iter().zip(m).zip(b) {
        let (Some(p), Some(q), Some(c)) = (*p, *q, *c) else { continue };
        let d = c - p;
        let mid = Point3::new(p.x + 0.5 * d.x, p.y + 0.5 * d.y, p.z + 0.5 * d.z);
        let e = q - mid;
        (off, far) = (off.max(e.dot(e).sqrt()), far.max(d.dot(d).sqrt()));
    }
    (off, far)
}

/// Scans out from pass `a` (at `th`) up to `rest` and stops at the
/// first sample whose gap exceeds `step` (or, with `settle`, at one
/// whose gap lands within 1e-4 of `step`). Each span between two
/// samples is taken only when no centre moves more than [`SCAN`]
/// stepovers across it and every centre at its midpoint stands within
/// the chord margin of its chord; a span that fails is halved, down to
/// the chord margin's arc at `reach` (where a jump in the ground is
/// sampled as it is). Distance to a pass is convex along a chord, so
/// no offset inside a taken span stands farther from pass `a` than
/// its farther end plus about that margin: the scan never steps past
/// a crossing wider than that.
fn scan(f: &Field<'_>, a: &Row, th: f64, rest: f64, step: f64, reach: f64, settle: bool) -> Result<Scan, GenError> {
    let res = SCAN * step;
    let (wide, fine) = ((res / reach).max(1e-12), (f.margin / reach).max(1e-12));
    let mut out = Scan { lo: 0.0, glo: 0.0, lo_row: a.clone(), hi: None };
    let mut h = wide;
    loop {
        let mut x = (out.lo + h).min(rest);
        let mut row = f.row(th + x)?;
        let mut mid = f.row(th + 0.5 * (out.lo + x))?;
        loop {
            let (off, far) = bend(&out.lo_row, &mid, &row);
            if x - out.lo <= fine || (far <= res && off <= f.margin) {
                break;
            }
            (x, row) = (0.5 * (out.lo + x), mid);
            mid = f.row(th + 0.5 * (out.lo + x))?;
        }
        h = x - out.lo;
        for (at, r) in [(out.lo + 0.5 * h, mid), (x, row)] {
            let g = gap(f, a, &r).0;
            // A NaN gap fails closed: read as a crossing, never a hold.
            if g.is_nan() || g > step {
                out.hi = Some((at, g));
                return Ok(out);
            }
            (out.lo, out.glo, out.lo_row) = (at, g, r);
        }
        if x >= rest || (settle && step - out.glo <= 1e-4 * step) {
            return Ok(out);
        }
        h = (2.0 * h).min(wide);
    }
}

/// Whether every offset from pass `a` (at `th`) up to `th + dx` holds
/// `step` to pass `a`, read at the scan's resolution.
fn holds(f: &Field<'_>, a: &Row, th: f64, dx: f64, step: f64) -> Result<bool, GenError> {
    let s = scan(f, a, th, dx, step, reach_of(f, a), false)?;
    Ok(s.hi.is_none() && s.lo >= dx)
}

/// The largest centre turn radius of a row (at least the ball radius).
fn reach_of(f: &Field<'_>, a: &Row) -> f64 {
    a.iter().flatten().map(|&c| turn_radius(f.basis, f.rho(c))).fold(f.r, f64::max)
}

/// The largest offset step from pass `a` (at `th`) whose centres keep
/// `step` at every station, up to `rest` (the turn's end, where the
/// next pass is pass 1 again), before the FIRST crossing: the scan
/// ([`scan`]) walks out until it meets one, and a safeguarded secant
/// search then refines inside that bracket only. Its answer is always
/// a step whose gap was measured within `step`.
fn advance(f: &Field<'_>, a: &Row, th: f64, rest: f64, step: f64, reach: f64) -> Result<(f64, Row), GenError> {
    let Scan { mut lo, mut glo, mut lo_row, hi } = scan(f, a, th, rest, step, reach, true)?;
    let Some((mut h, mut gh)) = hi else {
        return Ok((lo, lo_row));
    };
    for _ in 0..48 {
        if step - glo <= 1e-4 * step || h - lo <= 1e-9 * h.max(1e-12) {
            break;
        }
        let s = lo + (h - lo) * (step - glo) / (gh - glo).max(1e-300);
        let x = s.clamp(lo + 0.05 * (h - lo), h - 0.05 * (h - lo));
        let row = f.row(th + x)?;
        let g = gap(f, a, &row).0;
        if g <= step {
            (lo, glo, lo_row) = (x, g, row);
        } else {
            (h, gh) = (x, g);
        }
    }
    Ok((lo, lo_row))
}
