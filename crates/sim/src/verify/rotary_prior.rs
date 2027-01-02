//! #9989: earlier cutting operations conservatively carved out of the rotary
//! field before judging the current operation's shank, holder, and rapids.
//!
//! Each earlier cutter is shrunk inward by `margin` on every free face
//! ([`super::rotary_geom::prior_shapes`]) so chord sagitta, post arc fit, and
//! rounding never hide standing stock. Moves that are unsafe to interpolate
//! err toward keeping stock:
//! - rapids and non-finite moves carve nothing;
//! - moves that state a C-axis `rotary` angle or an `arc` carve nothing;
//! - in a path that states a pose, nothing carves before the first pose;
//! - a move turning both rotary axes carves only its known endpoints;
//! - a move turning one rotary axis carves its interior only when the chord
//!   bow at the move's radial reach stays within half of `margin`.
//!
//! Provenance: our own composition over `rotary_field` and `rotary_geom`;
//! no vendor source consulted.

use crate::cl::{axis_to_angles, Move, MoveKind};
use crate::geometry::Point3;

use super::probe::Cutter;
use super::rotary::{dist, lerp, pose, MAX_SAMPLES};
use super::rotary_field::Field;
use super::rotary_geom::{add_s, dot, p3, prior_shapes, sub};

/// One earlier cutting operation of the setup: its tip moves and its solid
/// milling cutter, shrunk by `margin` (mm) when carved into the rotary field.
pub struct PriorRotaryCut<'a> {
    pub moves: &'a [Move],
    pub cutter: &'a Cutter,
    /// Safety margin subtracted from every cutting face (mm), e.g.
    /// `3.0 * ARC_FIT_TOL` (0.03 mm). Non-finite or negative skips the cut.
    pub margin: f64,
}

/// Conservatively carve every valid move of `priors` into `f`.
pub(super) fn carve_all(f: &mut Field, priors: &[PriorRotaryCut<'_>], step: f64) {
    if !(step.is_finite() && step > 0.0) {
        return;
    }
    for cut in priors {
        carve_one(f, cut, step);
    }
}

fn radial_reach(f: &Field, a: Point3, b: Point3) -> f64 {
    let rad = |p: Point3| {
        let d = sub(p3(p), f.o);
        let v = dot(d, f.u);
        let perp = add_s(d, f.u, -v);
        dot(perp, perp).sqrt()
    };
    rad(a).max(rad(b))
}

fn carve_one(f: &mut Field, cut: &PriorRotaryCut<'_>, step: f64) {
    if !(cut.margin.is_finite() && cut.margin >= 0.0) {
        return;
    }
    let fl = cut.cutter.flute_len;
    if !(fl.is_finite() && fl > cut.margin) {
        return;
    }
    let atoms = cut.cutter.atoms();
    if atoms.is_empty() {
        return;
    }
    let pilot = cut.cutter.pilot_band();
    let any_axis = cut.moves.iter().any(|m| m.axis.is_some());
    let mut held: Option<[f64; 3]> = (!any_axis).then_some([0.0, 0.0, 0.0]);
    let mut at = cut.moves.first().map_or(Point3::ZERO, |m| m.from);
    let mut prev_carved = false;
    for (i, m) in cut.moves.iter().enumerate() {
        let from_pose = held;
        let to_pose = m.axis.map(axis_to_angles).or(held);
        let from = if i == 0 { m.from } else { at };
        at = m.to;
        held = to_pose;
        if m.kind == MoveKind::Rapid
            || !(m.from.is_finite() && m.to.is_finite())
            || m.rotary.is_some()
            || m.arc.is_some()
        {
            prev_carved = false;
            continue;
        }
        let Some(tp) = to_pose else {
            prev_carved = false;
            continue;
        };
        // First move stating a pose starts on that pose (matching `rotary_hits_after`).
        let fp = from_pose.unwrap_or(tp);
        let da = (tp[0] - fp[0]).abs();
        let db = (tp[1] - fp[1]).abs();
        let dth = da.max(db);
        let both_turn = da > 1e-9 && db > 1e-9;
        let bow = radial_reach(f, from, m.to) * (1.0 - (dth.to_radians() * 0.5).cos());
        let sweep = !both_turn && (dth <= 1e-9 || bow <= 0.5 * cut.margin);
        let connected = prev_carved && m.from == from;
        let carve_at = |f: &mut Field, tip: Point3, a: [f64; 3]| {
            let cut_shapes = prior_shapes(&atoms, tip, a, fl, pilot, cut.margin);
            if !cut_shapes.is_empty() {
                f.carve_shapes(cut_shapes);
            }
        };
        if sweep {
            let len = dist(from, m.to);
            let n = ((len / step).ceil() as usize).max((dth / 2.0).ceil() as usize).clamp(1, MAX_SAMPLES);
            let k0 = usize::from(connected);
            for k in k0..=n {
                let s = k as f64 / n as f64;
                carve_at(f, lerp(from, m.to, s), pose(fp, tp, s));
            }
        } else {
            if !connected {
                carve_at(f, from, pose(fp, tp, 0.0));
            }
            carve_at(f, m.to, pose(fp, tp, 1.0));
        }
        prev_carved = true;
    }
}

#[cfg(test)]
#[path = "rotary_prior_tests.rs"]
mod tests;
