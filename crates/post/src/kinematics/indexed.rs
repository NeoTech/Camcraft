// Provenance: clean-room implementation from public XYZAC table-table trunnion geometry and Rodrigues rotation math.

//! The A and C of an indexed (3+2) section on a non-RTCP AC trunnion, as a
//! script that declares `trunnionIndexedAngles = true` posts them (#5312).
//!
//! The rule, step for step as `mach4.cps` (`preparePose`, `solveAcPose`)
//! applies it, so the machine check judges the pose the script writes:
//! - The tool axis comes from the stream's A, B and C letters
//!   (`cl::angles_to_axis`); a section with no rotary words is upright.
//! - A section is tilted when its axis is off Z, or when it states a C. An
//!   upright section indexes to the zero offsets (C into `[0, 360)` on a
//!   rollover C).
//! - A tilted section takes the A that turns the axis onto the C cone (two
//!   branches, `δ ± α`), the C that turns it onto the axis (held at the
//!   modal C on the pole), and of each A turn (±2) and C turn (±3, or the
//!   one turn in `[0, 360)` on a rollover C) inside travel, the pair
//!   nearest the modal pose in `|ΔA| + |ΔC|`; the first of equal pairs
//!   wins. With no modal pose, the zero offsets are the reference.
//! - No pair inside travel: no pose (the script refuses the section by
//!   name).

use std::f64::consts::PI;

use crate::cl::angles_to_axis;

use super::types::AcTrunnionConfig;

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn scale(a: [f64; 3], s: f64) -> [f64; 3] {
    [a[0] * s, a[1] * s, a[2] * s]
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn norm(a: [f64; 3]) -> f64 {
    dot(a, a).sqrt()
}

fn rodrigues(k: [f64; 3], ang: f64, v: [f64; 3]) -> [f64; 3] {
    let (s, c) = ang.sin_cos();
    let kxv = cross(k, v);
    let kv = dot(k, v);
    let omc = 1.0 - c;
    [
        v[0] * c + kxv[0] * s + k[0] * kv * omc,
        v[1] * c + kxv[1] * s + k[1] * kv * omc,
        v[2] * c + kxv[2] * s + k[2] * kv * omc,
    ]
}

/// An angle (rad) into `[-π, π]`, as the script reduces it.
fn norm_angle(r: f64) -> f64 {
    let two_pi = 2.0 * PI;
    let mut r = r % two_pi;
    if r > PI {
        r -= two_pi;
    }
    if r < -PI {
        r += two_pi;
    }
    r
}

/// An angle (deg) into `[0, 360)`, with the script's snap to 0 within 0.0005.
fn mod360(d: f64) -> f64 {
    let mut r = d % 360.0;
    if r < 0.0 {
        r += 360.0;
    }
    if !(0.0005..359.9995).contains(&r) {
        r = 0.0;
    }
    r
}

fn in_bounds(v: f64, travel: Option<(f64, f64)>) -> bool {
    travel.is_none_or(|(lo, hi)| v >= lo - 1e-6 && v <= hi + 1e-6)
}

/// The A and C (deg) at which an indexed section is posted: `stream_abc`
/// is the section's stream A, B and C (deg; `None` for an upright section
/// with no rotary words), `modal` the A and C the program last indexed to,
/// and `c_rollover` whether C is posted in `[0, 360)` (the machine's C
/// `rollover`, or the script's `rolloverMode` option). `None` when no pose
/// inside travel gives the tool axis (see the module rule).
#[must_use]
pub fn indexed_angles(
    cfg: &AcTrunnionConfig,
    c_rollover: bool,
    stream_abc: Option<[f64; 3]>,
    modal: Option<(f64, f64)>,
) -> Option<(f64, f64)> {
    let u = match stream_abc {
        Some(abc) => angles_to_axis(abc)?,
        None => [0.0, 0.0, 1.0],
    };
    let vertical = u[0].abs() < 1e-6 && u[1].abs() < 1e-6 && u[2] > 1.0 - 1e-6;
    let tilted = stream_abc.is_some_and(|abc| !vertical || abc[2].abs() > 1e-6);
    let (a_zero, c_zero) = (cfg.a.zero_offset_deg, cfg.c.zero_offset_deg);
    let pose = if tilted {
        let (a_ref, c_ref) = modal.unwrap_or((a_zero, c_zero));
        solve(cfg, c_rollover, u, a_ref, c_ref)?
    } else {
        (a_zero, if c_rollover { mod360(c_zero) } else { c_zero })
    };
    (in_bounds(pose.0, cfg.a.travel) && in_bounds(pose.1, cfg.c.travel)).then_some(pose)
}

fn solve(cfg: &AcTrunnionConfig, c_rollover: bool, u: [f64; 3], a_ref: f64, c_ref: f64) -> Option<(f64, f64)> {
    let unit = |v: [f64; 3]| {
        let n = norm(v);
        (n >= 1e-6).then(|| scale(v, 1.0 / n))
    };
    let (ka, kc) = (unit(cfg.a.axis)?, unit(cfg.c.axis)?);
    let s = [0.0, 0.0, 1.0];
    let a_sign = cfg.a.sign.unwrap_or(cfg.sign).factor();
    let c_sign = cfg.c.sign.unwrap_or(cfg.sign).factor();
    let (a_zero, c_zero) = (cfg.a.zero_offset_deg, cfg.c.zero_offset_deg);

    let c0 = dot(kc, ka) * dot(ka, s);
    let c1 = dot(kc, s) - c0;
    let c2 = -dot(kc, cross(ka, s));
    let rhs = dot(kc, u) - c0;
    let amp = (c1 * c1 + c2 * c2).sqrt();
    if amp < 1e-12 {
        return None;
    }
    let cos_val = rhs / amp;
    if !(-1.0 - 1e-5..=1.0 + 1e-5).contains(&cos_val) {
        return None;
    }
    let cos_val = cos_val.clamp(-1.0, 1.0);
    let (delta, alpha) = (c2.atan2(c1), cos_val.acos());
    let phi_as = if alpha > 1e-7 { vec![norm_angle(delta + alpha), norm_angle(delta - alpha)] } else { vec![norm_angle(delta)] };

    let mut best: Option<(f64, f64)> = None;
    let mut best_score = f64::INFINITY;
    for phi_a in phi_as {
        let w = rodrigues(ka, -phi_a, s);
        let u_perp = sub(u, scale(kc, dot(kc, u)));
        let phi_c = if norm(u_perp) <= 1e-6 {
            norm_angle(c_sign * (c_ref - c_zero).to_radians())
        } else {
            let w_perp = sub(w, scale(kc, dot(kc, w)));
            dot(w_perp, cross(kc, u_perp)).atan2(dot(w_perp, u_perp))
        };
        let a_base = a_zero + a_sign * phi_a.to_degrees();
        let c_base = c_zero + c_sign * phi_c.to_degrees();
        for ka_turn in -2..=2 {
            let a_cand = a_base + 360.0 * f64::from(ka_turn);
            if !in_bounds(a_cand, cfg.a.travel) {
                continue;
            }
            let c_turns: Vec<f64> = if c_rollover {
                vec![mod360(c_base)]
            } else {
                (-3..=3).map(|k| c_base + 360.0 * f64::from(k)).collect()
            };
            for c_cand in c_turns {
                if !in_bounds(c_cand, cfg.c.travel) {
                    continue;
                }
                let score = (a_cand - a_ref).abs() + (c_cand - c_ref).abs();
                if score < best_score {
                    best_score = score;
                    best = Some((a_cand, c_cand));
                }
            }
        }
    }
    best
}
