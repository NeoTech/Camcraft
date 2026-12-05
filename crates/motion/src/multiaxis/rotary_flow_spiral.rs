//! The Rotary Flow continuous spiral (#5584): ONE curve between the
//! band's two selected edges. In the developed band the spiral is the
//! integral curve that advances the cross fraction one stepover per
//! revolution while theta circulates ONE way: revolution `m` walks the
//! band's place `u` from 0 to 1 at cross `(m + u) / spans`, so
//! consecutive turns stand one stepover apart across the band for the
//! whole wind, and the curve enters on the first edge's guide point
//! and leaves on the second edge. There is no lap seam, no link move
//! and no wrap the long way round: where the pair does not close
//! exactly (a picked edge loop the mesher left open by less than the
//! stepover), the curve rides the surface across the gap the short way
//! forward, every crossing station pushed out by the same oracle.
//!
//! The spiral needs a FULL band: both guides wound the same whole
//! number of turns and the pair's seam ends standing within one
//! stepover at the band's own cross fractions. An open pair keeps the
//! lap+link ramp (`rotary_flow_ramp`); the `SpiralLap` style forces
//! that ramp even on a full band.
//!
//! Provenance: constant-lead helical interpolation on developed
//! cylindrical bands (dv/ds = stepover / (2 pi R)) from published
//! 4-axis CAM practice; the chord walk, the push-out and the swept
//! seam law are the pass and ramp modules' own. No vendor material
//! consulted.

use crate::geometry::{Point3, Triangle};
use crate::machining2d::GenError;

use super::axis::Axis;
use super::radial_drop::RadialDrop;
use super::rotary_flow_pass::{
    PUSH_CAP, PassOut, PushFail, Walk, ball_center, blend_track, cyl_of, station,
};
use super::rotary_flow_unwrap::{Basis, TAU, Unwrapped};

/// The whole-turn reading of a track's winding: how many revolutions
/// its unwound azimuth spans, `None` when the span is not a whole
/// number of turns to within a quarter turn (a count it does not
/// state).
fn turns(t: &Unwrapped) -> Option<f64> {
    let (Some(&first), Some(&last)) = (t.th.first(), t.th.last()) else {
        return None;
    };
    let span = last - first;
    let k = (span / TAU).round();
    ((span - k * TAU).abs() <= 0.25 * TAU).then_some(k)
}

/// The developed seam gap: how far the band's place-1 end stands from
/// its place-0 start at cross fraction `t`, in world distance. A full
/// band closes to the corner-lattice dust; a picked edge loop the
/// mesher left open reads the missing arc here.
fn seam_gap(ax: &Axis, b: &Basis, a: &Unwrapped, e: &Unwrapped, t: f64) -> f64 {
    let (th1, v1, r1) = blend_track(a, e, t, 1.0);
    let (th0, v0, r0) = blend_track(a, e, t, 0.0);
    let d = station(ax, b, th1, v1, r1) - station(ax, b, th0, v0, r0);
    d.dot(d).sqrt()
}

/// Is the aligned pair a FULL band the spiral can wind? Both guides
/// must state the same whole winding, and the seam ends must stand
/// within `step` at the band's own cross fractions - the gap is then
/// development dust under one stepover, the same lattice the chain
/// cleaner collapses, and the blend of the two ends' offsets stays
/// within it at every cross fraction in between.
pub(super) fn band_is_full(ax: &Axis, b: &Basis, a: &Unwrapped, e: &Unwrapped, step: f64) -> bool {
    let (Some(ka), Some(kb)) = (turns(a), turns(e)) else {
        return false;
    };
    ka == kb
        && seam_gap(ax, b, a, e, 0.0) <= step
        && seam_gap(ax, b, a, e, 0.5) <= step
        && seam_gap(ax, b, a, e, 1.0) <= step
}

/// The revolutions the band's spiral walks, `m_start .. m_end`: one
/// revolution per stepover span. EVERY band walks its first
/// revolution, first band or not: the shared boundary chain of a later
/// band is the previous band's cut at that band's one exit point
/// alone - the previous spiral touches the chain nowhere else - so the
/// strip one stepover past the chain is this band's own to sweep. A
/// range that opened at revolution 1 left that strip uncut at each
/// later band's start. A lap band's closing revolution is the entry
/// one (the band closes on itself), so it is dropped - like the pass
/// family's closing pass - but a one-span lap keeps its only
/// revolution. `None` when the range is empty: the band falls back to
/// the pass family.
pub(super) fn spiral_range(lap: bool, spans: usize) -> Option<(usize, usize)> {
    let spans = spans.max(1);
    let (m0, m1) = if lap {
        (0, (spans - 1).max(1))
    } else {
        (0, spans)
    };
    (m0 < m1).then_some((m0, m1))
}

/// The spiral's answer: the chorded ball centers of the whole curve,
/// and whether the walk had to accept a span at the depth cap.
pub(super) struct SpiralOut {
    pub centers: Vec<Point3>,
    pub depth_capped: bool,
}

/// The station oracle of the spiral at revolution `m`, place `u`: the
/// blend read at cross `(m + u) / spans`, pushed out along its radial
/// until the oracle clears - the pass module's own read, named for the
/// spiral.
#[allow(clippy::too_many_arguments)] // one station's flat read
fn station_at(
    ax: &Axis,
    basis: &Basis,
    facets: &[Triangle],
    boxes: &[[f64; 6]],
    a: &Unwrapped,
    e: &Unwrapped,
    drop: &RadialDrop,
    m: usize,
    u: f64,
    spans: f64,
    r: f64,
    tol: f64,
) -> Result<Point3, GenError> {
    let t = (m as f64 + u) / spans;
    let (th, v, rho) = blend_track(a, e, t, u);
    let contact = drop.centre_radius(v, th);
    ball_center(ax, basis, facets, boxes, th, v, rho, r, tol, contact).map_err(|why| {
        let msg = match why {
            PushFail::Blocked => format!(
                "the spiral at revolution {m} cross {t:.2} cannot push the ball clear within \
                 {PUSH_CAP} radii - the band is narrower than the tool there"
            ),
            PushFail::Precision => format!(
                "the spiral at revolution {m} cross {t:.2} stands so far from the axis that a \
                 {:.3} mm push-out step is lost in the float spacing",
                0.25 * r
            ),
        };
        GenError::invalid_at(
            format!("Rotary Flow: {msg}"),
            station(ax, basis, th, v, rho),
        )
    })
}

/// The seam crossing: from revolution `m`'s end station to revolution
/// `m + 1`'s start station when the band does not close exactly. The
/// curve rides the surface across the gap the SHORT way forward - the
/// cylindrical blend of the two stations' own coordinates, chorded by
/// the same walk, every station pushed out by the oracle - so theta
/// stays one-directional and the gap's ground is cut. A crossing the
/// swept-ball law refuses is refused by name (the Lift link is the
/// way back), never posted.
#[allow(clippy::too_many_arguments)] // one crossing's flat read
fn seam_crossing(
    ax: &Axis,
    basis: &Basis,
    facets: &[Triangle],
    boxes: &[[f64; 6]],
    drop: &RadialDrop,
    end: Point3,
    start: Point3,
    m: usize,
    r: f64,
    tol: f64,
    out: &mut PassOut,
) -> Result<(), GenError> {
    let refuse = |msg: String, at: Point3| GenError::invalid_at(format!("Rotary Flow: {msg}"), at);
    let (v_e, th_e, rho_e) = cyl_of(ax, basis, end);
    let (v_s, th_s, rho_s) = cyl_of(ax, basis, start);
    let (Some(rho_e), Some(rho_s)) = (rho_e, rho_s) else {
        return Err(refuse(
            "the spiral's seam crossing reads a station on the axis line - no azimuth to cross \
             by"
            .into(),
            start,
        ));
    };
    // The short way forward in theta: the gap's own arc, never the
    // whole revolution backwards (the wrap the lap+link took).
    let mut dth = (th_s - th_e).rem_euclid(TAU);
    if dth > std::f64::consts::PI {
        dth -= TAU;
    }
    let at = |f: f64| -> Result<Point3, GenError> {
        let th = th_e + dth * f;
        let v = v_e + (v_s - v_e) * f;
        let rho = rho_e + (rho_s - rho_e) * f;
        let contact = drop.centre_radius(v, th);
        ball_center(ax, basis, facets, boxes, th, v, rho, r, tol, contact).map_err(|why| {
            let msg = match why {
                PushFail::Blocked => format!(
                    "the spiral's seam crossing at revolution {m} cannot push the ball clear \
                     within {PUSH_CAP} radii - the band is narrower than the tool there"
                ),
                PushFail::Precision => format!(
                    "the spiral's seam crossing at revolution {m} stands so far from the axis \
                     that a {:.3} mm push-out step is lost in the float spacing",
                    0.25 * r
                ),
            };
            GenError::invalid_at(
                format!("Rotary Flow: {msg}"),
                station(ax, basis, th, v, rho),
            )
        })
    };
    // A uniform seed over the crossing's own parameter; the walk
    // bisects each span to the tolerance and the swept-ball law.
    const SEEDS: usize = 8;
    let p0 = at(0.0)?;
    let walk = Walk {
        at: &at,
        facets,
        boxes,
        r,
        tol,
        what: "Rotary Flow: the spiral seam crossing",
    };
    let mut last = p0;
    for s in 0..SEEDS {
        let fa = s as f64 / SEEDS as f64;
        let fb = (s + 1) as f64 / SEEDS as f64;
        let pb = if s + 1 == SEEDS { at(1.0)? } else { at(fb)? };
        walk.flatten(fa, last, fb, pb, 0, out)?;
        last = pb;
    }
    Ok(())
}

/// The continuous spiral over the full band `(a, e)`: revolutions
/// `m_start .. m_end` of the `spans`-division, one chorded curve,
/// walked with the pass module's own chord law against one station
/// budget. Where the band closes only to the corner-lattice dust the
/// revolutions hand over directly; where it stands open by more, the
/// seam crossing rides the surface across.
#[allow(clippy::too_many_arguments)] // one spiral's flat read
pub(super) fn spiral_band(
    ax: &Axis,
    basis: &Basis,
    facets: &[Triangle],
    boxes: &[[f64; 6]],
    a: &Unwrapped,
    e: &Unwrapped,
    drop: &RadialDrop,
    m_start: usize,
    m_end: usize,
    spans: usize,
    cell: f64,
    r: f64,
    tol: f64,
) -> Result<SpiralOut, GenError> {
    let spans = spans.max(1) as f64;
    // The place knots both chains state: the same union flow_pass
    // walks, so every blend kink is a chord endpoint.
    let mut knots: Vec<f64> = a.u.iter().chain(e.u.iter()).copied().collect();
    knots.sort_by(|x, y| x.total_cmp(y));
    knots.dedup_by(|x, y| (*x - *y).abs() < 1e-12);
    if knots.len() < 2 {
        return Err(GenError::Empty(
            "Rotary Flow: a guide pair left no arc-length knot to walk".into(),
        ));
    }
    if (*knots.last().unwrap_or(&0.0) - 1.0).abs() > 1e-9 {
        knots.push(1.0);
    }
    let mut out = PassOut {
        centers: Vec::new(),
        depth_capped: false,
    };
    // The entry: revolution `m_start`'s place-0 station - the first
    // edge's own guide point.
    let first = station_at(ax, basis, facets, boxes, a, e, drop, m_start, 0.0, spans, r, tol)?;
    out.centers.push(first);
    let mut last = first;
    for m in m_start..m_end {
        let at = |u: f64| station_at(ax, basis, facets, boxes, a, e, drop, m, u, spans, r, tol);
        let walk = Walk {
            at: &at,
            facets,
            boxes,
            r,
            tol,
            what: "Rotary Flow: the spiral",
        };
        for span in 0..knots.len() - 1 {
            let (u0, u1) = (knots[span], knots[span + 1]);
            let p0 = if span == 0 { last } else { at(u0)? };
            let p1 = at(u1)?;
            walk.flatten(u0, p0, u1, p1, 0, &mut out)?;
        }
        last = at(1.0)?;
        // The handover to the next revolution: across the seam gap the
        // short way forward, on the surface.
        if m + 1 < m_end {
            let start = station_at(ax, basis, facets, boxes, a, e, drop, m + 1, 0.0, spans, r, tol)?;
            let d = start - last;
            if d.dot(d).sqrt() > 4.0 * cell {
                seam_crossing(ax, basis, facets, boxes, drop, last, start, m, r, tol, &mut out)?;
                last = out.centers.last().copied().ok_or_else(|| {
                    GenError::Invalid("Rotary Flow: the spiral lost its place".into())
                })?;
            } else {
                // The pair closes to the chain cleaner's own dust: the
                // next revolution's walk hands over through `last`.
                last = start;
            }
        }
    }
    Ok(SpiralOut {
        centers: out.centers,
        depth_capped: out.depth_capped,
    })
}

#[cfg(test)]
mod tests {
    use super::super::rotary_flow_unwrap::basis;
    use super::*;
    use crate::geometry::Triangle;

    fn p3(x: f64, y: f64, z: f64) -> Point3 {
        Point3::new(x, y, z)
    }

    fn ax() -> Axis {
        Axis {
            origin: Point3::ZERO,
            dir: p3(0.0, 0.0, 1.0),
        }
    }

    /// A cylinder's wall about world Z: `n` side quads from z0 to z1.
    fn cylinder(n: usize, r: f64, z0: f64, z1: f64) -> Vec<Triangle> {
        let pt = |th: f64, z: f64| p3(r * th.cos(), r * th.sin(), z);
        let mut f = Vec::with_capacity(2 * n);
        for j in 0..n {
            let (t0, t1) = (TAU * j as f64 / n as f64, TAU * (j + 1) as f64 / n as f64);
            let (a0, a1) = (pt(t0, z0), pt(t1, z0));
            let (b0, b1) = (pt(t0, z1), pt(t1, z1));
            f.push(Triangle::new(a0, a1, b1));
            f.push(Triangle::new(a0, b1, b0));
        }
        f
    }

    /// An unwrapped closed ring at radius `rho` and station `v`,
    /// `n` vertices, the closing span carried.
    fn ring(n: usize, rho: f64, v: f64) -> Unwrapped {
        Unwrapped {
            th: (0..=n).map(|k| TAU * k as f64 / n as f64).collect(),
            v: vec![v; n + 1],
            rho: vec![rho; n + 1],
            u: (0..=n).map(|k| k as f64 / n as f64).collect(),
        }
    }

    #[test]
    fn the_range_law_walks_every_bands_first_turn_and_drops_the_laps_closing_one() {
        assert_eq!(spiral_range(false, 10), Some((0, 10)));
        // A later band walks its first revolution too: the previous
        // band's spiral touches the shared boundary chain at its one
        // exit point alone, so the strip one stepover past the chain is
        // this band's own to cut. A range that opened at revolution 1
        // left that strip uncut at each later band's start.
        assert_eq!(spiral_range(false, 10), Some((0, 10)));
        assert_eq!(spiral_range(true, 10), Some((0, 9)));
        // A one-span lap keeps its only revolution.
        assert_eq!(spiral_range(true, 1), Some((0, 1)));
        // A one-span later band walks its only revolution - the whole
        // band, from the shared chain to the far edge.
        assert_eq!(spiral_range(false, 1), Some((0, 1)));
    }

    #[test]
    fn a_full_band_is_read_and_open_or_mismatched_ones_are_not() {
        let b = basis(&ax()).unwrap();
        let a = ring(24, 10.0, 2.0);
        let full = ring(24, 10.0, 6.0);
        assert!(
            band_is_full(&ax(), &b, &a, &full, 2.0),
            "two closed rings at one radius and station range are a full band"
        );
        // An open pair: the second chain advances in station (a
        // helix), its ends never meet.
        let mut helix = ring(24, 10.0, 0.0);
        helix.v = (0..=24).map(|k| 3.0 * k as f64 / 24.0).collect();
        assert!(
            !band_is_full(&ax(), &b, &a, &helix, 2.0),
            "a helix pair is not a full band"
        );
        // A wound-against pair: the winding counts disagree.
        let mut back = ring(24, 10.0, 6.0);
        back.reverse();
        assert!(
            !band_is_full(&ax(), &b, &a, &back, 2.0),
            "a backwards-wound pair is not a full band"
        );
        // A seam gap over the stepover: the band does not close. Two
        // open loops that each miss their closing quarter turn read a
        // TAU/4 gap: R 10 * TAU/4 = 15.7 mm of missing arc.
        let mut a4 = ring(24, 10.0, 2.0);
        let mut e4 = ring(24, 10.0, 6.0);
        for t in [&mut a4, &mut e4] {
            t.th.truncate(19); // 0 .. 3/4 TAU
            t.v.truncate(19);
            t.rho.truncate(19);
            t.u.truncate(19);
        }
        assert!(
            !band_is_full(&ax(), &b, &a4, &e4, 2.0),
            "a quarter-turn seam gap is over the stepover"
        );
    }

    /// The station advance from one revolution to the next at the same
    /// unwound azimuth: for each center, the center whose unwound
    /// azimuth stands closest to one whole turn earlier, and how far
    /// its station stands away.
    fn stepover_read(ax: &Axis, b: &Basis, centers: &[Point3]) -> Vec<f64> {
        let mut out = Vec::new();
        let mut unwound: Vec<(f64, f64)> = Vec::with_capacity(centers.len());
        for c in centers {
            let (_, th, _) = cyl_of(ax, b, *c);
            let th = match unwound.last() {
                Some(&(pt, _)) => {
                    let raw = (th - (pt % TAU)).rem_euclid(TAU);
                    let raw = if raw > std::f64::consts::PI {
                        raw - TAU
                    } else {
                        raw
                    };
                    pt + raw
                }
                None => th,
            };
            let (_, v, _) = cyl_of(ax, b, *c);
            unwound.push((th, v));
        }
        for i in 0..unwound.len() {
            let mut best: Option<(f64, usize)> = None;
            let mut j = i;
            while j > 0 {
                j -= 1;
                let err = (unwound[i].0 - unwound[j].0 - TAU).abs();
                if err > 0.3 && unwound[i].0 - unwound[j].0 > TAU + 0.3 {
                    break;
                }
                if best.is_none_or(|(be, _)| err < be) {
                    best = Some((err, j));
                }
            }
            if let Some((err, j)) = best
                && err < 0.3
            {
                out.push((unwound[i].1 - unwound[j].1).abs());
            }
        }
        out
    }

    #[test]
    fn the_spiral_walk_advances_one_stepover_per_revolution_and_one_direction() {
        // A full band: two closed rings at R 10, stations 2 and 6, at
        // a 1.0 mm stepover: spans = 4, four revolutions, each
        // advancing one stepover in station while theta circulates one
        // way. The entry is the first edge's own guide point.
        let b = basis(&ax()).unwrap();
        let facets = cylinder(48, 10.0, 2.0, 6.0);
        let boxes = super::super::rotary_flow_pass::boxes_of(&facets);
        let drop = RadialDrop::new(&facets, &ax(), 1.0).expect("the radial drop builds");
        let a = ring(24, 10.0, 2.0);
        let e = ring(24, 10.0, 6.0);
        let out = spiral_band(
            &ax(), &b, &facets, &boxes, &a, &e, &drop, 0, 4, 4, 1e-6, 1.0, 0.01,
        )
            .expect("the full band's spiral walks");
        assert!(
            out.centers.len() >= 8,
            "the spiral held {} stations",
            out.centers.len()
        );
        // The entry is edge a's own guide point, pushed out to the
        // ball radius.
        let entry = out.centers[0];
        let (v, _, rho) = cyl_of(&ax(), &b, entry);
        assert!((v - 2.0).abs() < 1e-6, "the entry stands at station {v}");
        let rho = rho.expect("the entry states a radius off the axis");
        assert!(
            (rho - 11.01).abs() < 0.02,
            "the entry rides at rho {rho}, the ball radius off the wall"
        );
        // Theta circulates ONE way: every unwound step advances.
        let mut prev: Option<f64> = None;
        let mut total = 0.0f64;
        for c in &out.centers {
            let (_, th, _) = cyl_of(&ax(), &b, *c);
            if let Some(pt) = prev {
                let d = th - pt;
                let d = if d.abs() > std::f64::consts::PI {
                    d - d.signum() * TAU
                } else {
                    d
                };
                assert!(d > -1e-6, "the spiral stepped {d:.6} rad backwards");
                total += d;
            }
            prev = Some(th);
        }
        assert!(
            (total - 4.0 * TAU).abs() < 0.2,
            "the spiral wound {total:.3} rad, not four revolutions"
        );
        // Each full revolution advances one stepover in station: the
        // station at the same unwound azimuth one turn on differs by
        // at most the stepover plus the walk's own dust.
        for d in stepover_read(&ax(), &b, &out.centers) {
            assert!(
                d <= 1.0 + 0.05,
                "a turn advanced {d:.4} in station, over the stepover's reach"
            );
        }
    }

    #[test]
    fn a_seam_gap_crosses_the_short_way_without_a_wrap() {
        // The pair's guides are open loops: each misses its closing
        // arc, so the band stands open by TAU/24 of azimuth at R 10 =
        // 2.6 mm - over the dust, under the 4.0 mm stepover. The
        // spiral bridges each seam the short way forward: theta stays
        // one-directional through the crossing, and no step jumps the
        // whole revolution backwards.
        let b = basis(&ax()).unwrap();
        let facets = cylinder(48, 10.0, 2.0, 6.0);
        let boxes = super::super::rotary_flow_pass::boxes_of(&facets);
        let drop = RadialDrop::new(&facets, &ax(), 1.0).expect("the radial drop builds");
        let mut a = ring(24, 10.0, 2.0);
        let mut e = ring(24, 10.0, 6.0);
        // Drop the closing vertex: the unwound span reads TAU - step.
        a.th.truncate(24);
        a.v.truncate(24);
        a.rho.truncate(24);
        a.u.truncate(24);
        e.th.truncate(24);
        e.v.truncate(24);
        e.rho.truncate(24);
        e.u.truncate(24);
        assert!(
            band_is_full(&ax(), &b, &a, &e, 4.0),
            "a gap under the stepover is development dust"
        );
        let out = spiral_band(
            &ax(), &b, &facets, &boxes, &a, &e, &drop, 0, 4, 4, 1e-6, 1.0, 0.01,
        )
            .expect("the gapped band's spiral walks");
        let mut prev: Option<f64> = None;
        for c in &out.centers {
            let (_, th, _) = cyl_of(&ax(), &b, *c);
            if let Some(pt) = prev {
                let d = th - pt;
                let d = if d.abs() > std::f64::consts::PI {
                    d - d.signum() * TAU
                } else {
                    d
                };
                assert!(d > -1e-6, "the crossing stepped {d:.6} rad backwards");
                assert!(
                    d < std::f64::consts::PI,
                    "a step jumped {d:.6} rad - the long way"
                );
            }
            prev = Some(th);
        }
    }

    #[test]
    fn every_bands_first_turn_connects_to_the_previous_bands_end() {
        // Two stacked full bands on one cylinder wall: band 0 between
        // the stations 2 and 6 rings, band 1 between the stations 6 and
        // 10 rings - the station-6 ring is band 1's shared boundary
        // chain. Each band's spiral enters at the range law's own first
        // revolution. Band 0's exit is its last revolution's end on the
        // shared chain; band 1's entry must stand on that same chain
        // spot - its first revolution starts at cross 0, where the
        // previous band's coverage ends. A range law that omits a later
        // band's first turn starts band 1 one stepover into the band,
        // and this pin reads the gap.
        let b = basis(&ax()).unwrap();
        let facets = cylinder(48, 10.0, 2.0, 10.0);
        let boxes = super::super::rotary_flow_pass::boxes_of(&facets);
        let drop = RadialDrop::new(&facets, &ax(), 1.0).expect("the radial drop builds");
        let chains = [ring(24, 10.0, 2.0), ring(24, 10.0, 6.0), ring(24, 10.0, 10.0)];
        let mut prev_exit: Option<Point3> = None;
        for k in 0..2 {
            let (m0, m1) = spiral_range(false, 4).expect("the band's range is never empty");
            let out = spiral_band(
                &ax(), &b, &facets, &boxes, &chains[k], &chains[k + 1], &drop, m0, m1, 4, 1e-6,
                1.0, 0.01,
            )
            .expect("each stacked band's spiral walks");
            let entry = out.centers[0];
            let (v, _, _) = cyl_of(&ax(), &b, entry);
            assert!(
                (v - (2.0 + 4.0 * k as f64)).abs() < 1e-4,
                "band {k}'s entry stands at station {v}, not on its own first chain"
            );
            if let Some(exit) = prev_exit {
                let d = entry - exit;
                let gap = d.dot(d).sqrt();
                assert!(
                    gap < 0.05,
                    "band {k}'s entry stands {gap:.4} off the previous band's exit - its first \
                     turn was omitted"
                );
            }
            prev_exit = out.centers.last().copied();
        }
    }
}
