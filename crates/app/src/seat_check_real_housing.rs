//! Drawn-shape check against the screw housing of a built-in vise (#10324),
//! the housing twin of `seat_check_real_bed` (#10164).
//!
//! Provenance: our own geometry over `seat_check_housing::box_of`; polygon
//! clipping and parity check match `seat_check_real_bed_facets`.

use super::super::bed::{self, cut};
use super::super::housing;
use super::super::{Finding, Level, NOT_CHECKED, finding};
use super::facets::{Face, ROUNDING, Read, faces_at};
use super::{Piece, Vise};
use crate::geometry::{Point3, Triangle, transform_inverse_point, transform_point};
use crate::held_stock::TOL;
use crate::schema::Location;
use crate::vise::ViseParams;

/// How a body's drawn `facets` stand to the screw housing of vise `p` at `at`.
fn read(p: &ViseParams, at: &Location, facets: &[Triangle], stands: &Location) -> Read {
    let Some(h) = housing::box_of(p) else { return Read::Clear };
    let seen = |q: Point3| {
        let q = transform_inverse_point(transform_point(q, stands.pos, stands.rot), at.pos, at.rot);
        [q.x, q.y, q.z]
    };
    let facets: Vec<[[f64; 3]; 3]> = facets.iter().map(|t| [seen(t.a), seen(t.b), seen(t.c)]).collect();
    let mut shared = [(f64::INFINITY, f64::NEG_INFINITY); 3];
    for f in &facets {
        let mut poly = f.to_vec();
        for (axis, r) in h.iter().enumerate() {
            poly = cut(&poly, axis, r.0 + TOL + ROUNDING, 1.0);
            poly = cut(&poly, axis, r.1 - TOL - ROUNDING, -1.0);
        }
        for q in poly {
            for (k, s) in shared.iter_mut().enumerate() {
                *s = (s.0.min(q[k]), s.1.max(q[k]));
            }
        }
    }
    if shared[0].0.is_infinite() {
        let past = |(axis, r): (usize, &(f64, f64))| {
            let (lo, hi) = facets.iter().flatten().map(|q| q[axis]).fold((f64::INFINITY, f64::NEG_INFINITY), |on, v| (on.0.min(v), on.1.max(v)));
            lo > r.0 + 2.0 * TOL || hi < r.1 - 2.0 * TOL
        };
        if h.iter().enumerate().any(past) {
            return Read::Clear;
        }
        let mid = [0.5 * (h[0].0 + h[0].1), 0.5 * (h[1].0 + h[1].1)];
        let (under, over) = faces_at(&facets, mid, 0.5 * (h[2].0 + h[2].1));
        let even = |faces: &[Face]| faces.iter().map(|f| f.up).sum::<f64>() == 0.0;
        return match (under.len() % 2, over.len() % 2) {
            (1, 1) => Read::Deep((h[0].1 - h[0].0).min(h[1].1 - h[1].0).min(h[2].1 - h[2].0)),
            (0, 0) if even(&under) && even(&over) => Read::Clear,
            _ => Read::Open,
        };
    }
    let snap = |k: usize, (lo, hi): (f64, f64)| {
        let lo = if lo <= h[k].0 + TOL + 2.0 * ROUNDING { h[k].0 } else { lo };
        let hi = if hi >= h[k].1 - TOL - 2.0 * ROUNDING { h[k].1 } else { hi };
        (lo, hi)
    };
    let [x, y, z] = [snap(0, shared[0]), snap(1, shared[1]), snap(2, shared[2])];
    let out = [x.1 - h[0].0, h[0].1 - x.0, y.1 - h[1].0, h[1].1 - y.0, h[2].1 - z.0];
    let deep = out.into_iter().fold(f64::INFINITY, f64::min);
    if deep > TOL { Read::Deep(deep) } else { Read::Clear }
}

/// Add a finding for each piece whose drawn shape enters the screw housing of a built-in vise
/// without `bed`/`housing` already naming it by its sizes (#10324).
pub(super) fn judge(vises: &[Vise], pieces: &[Piece], (setup, from): (&str, &str), out: &mut Vec<Finding>) {
    for vise in vises.iter().filter(|v| v.steel.is_none()) {
        for piece in pieces {
            if piece.what.as_ref().is_some_and(|w| bed::is_in_the_housing(&vise.p, &vise.at, w, &piece.at)) {
                continue;
            }
            let verb = if piece.noun == "parallels" { "stand" } else { "stands" };
            match read(&vise.p, &vise.at, &piece.facets, &piece.at) {
                Read::Clear => {}
                Read::Deep(deep) => {
                    let what = format!("the {} '{}' {verb} {deep:.3} mm in the screw housing of the vise", piece.noun, piece.name);
                    let advice = format!("take the {} out of the screw housing of the vise", piece.noun);
                    bed::say(out, (&vise.name, setup, from), what, &advice, |_| true);
                }
                Read::Open => {
                    let seen = out.iter().any(|f| {
                        f.level == Level::Unchecked && f.kind == NOT_CHECKED && f.fixture == piece.name && f.setup == setup && f.what.contains(&format!("'{}'", vise.name))
                    });
                    if !seen {
                        let what = format!(
                            "it stands at the vise '{}', and '{}' has an imported shape: nothing checked if the two are in each other",
                            vise.name, piece.name
                        );
                        out.push(finding(&piece.name, setup, from, Level::Unchecked, NOT_CHECKED, what));
                    }
                }
            }
        }
    }
}
