//! The joint solution of one pose on a two-rotary tilt chain (#4417),
//! chosen for continuity from the angles the rotaries hold.
//!
//! Provenance: inverse kinematics of the serial chain Rx(A)·Ry(B)·Z
//! (J. J. Craig, "Introduction to Robotics", ch. 3-4: the two solutions
//! of a wrist, and the singular pose where the outer joint is free).
//! The rule is ours: the decision on #4417 (continuity, one judged pose,
//! a named refusal in place of a flip inside a cut).

use super::tilt_chain::{tilt_nest, Chain, Rotary, TiltNest, DUST};
use crate::post::cnc::lattice_angle;

/// The largest turn (deg) of either tilt rotary between two poses of one
/// cut, beyond the angle between their tool axes. The two joint
/// solutions of a pose are 180 deg apart in A, so the nearer one is never
/// more than 90 deg past the axis change while both are inside the
/// travel (a path near the pole turns A fast for a small axis change).
/// A larger turn means that the continuous branch left the travel and
/// only the other branch is left: a flip.
pub const CUT_TURN_MAX: f64 = 90.0;

/// The solution of one pose.
#[derive(Clone, Debug, PartialEq)]
pub struct Step {
    /// The joint angles [A, B, C] the post writes (unsigned, at the
    /// word's 0.001 deg).
    pub joints: [f64; 3],
    /// True when the joints are the letters as they come (no branch was
    /// chosen): the post keeps its own record of the pose.
    pub letters: bool,
    /// The held state after this pose.
    pub held: Option<[f64; 2]>,
    /// The refusal of a cut that has no continuous branch from the held
    /// angles to this pose. The joints are still the nearest solution.
    pub broken: Option<String>,
}

fn snap(v: f64) -> f64 {
    if v.abs() < DUST { 0.0 } else { v }
}

fn wrap(v: f64) -> f64 {
    let mut x = v % 360.0;
    if x > 180.0 {
        x -= 360.0;
    } else if x <= -180.0 {
        x += 360.0;
    }
    x
}

/// The word the control reads for `angle`: signed, at 0.001 deg.
fn word(r: &Rotary, angle: f64) -> f64 {
    lattice_angle(if r.table_rh { -angle } else { angle })
}

fn in_travel(r: &Rotary, angle: f64) -> bool {
    let w = word(r, angle);
    r.travel.is_none_or(|(lo, hi)| (lo..=hi).contains(&w))
}

/// The principal solution [A, B] (B in -90..90) of Rx(A)·Ry(B)·Z for the
/// axis of the pose-law letters `a`, `b`, at the word's 0.001 deg.
fn principal(a: f64, b: f64) -> [f64; 2] {
    if a.abs() <= DUST || b.abs() <= DUST {
        // One factor is the identity: the two products are equal.
        return [a, b];
    }
    let (sa, ca) = a.to_radians().sin_cos();
    let (sb, cb) = b.to_radians().sin_cos();
    let v = [sb * ca, -sa, cb * ca];
    let b1 = v[0].clamp(-1.0, 1.0).asin();
    let a1 = if b1.cos() < 1e-12 { 0.0 } else { (-v[1]).atan2(v[2]) };
    [lattice_angle(snap(a1.to_degrees())), lattice_angle(snap(b1.to_degrees()))]
}

/// The tool axis of the joints [A, B] on the chain Rx(A)·Ry(B)·Z.
fn chain_axis(j: [f64; 2]) -> [f64; 3] {
    let (sa, ca) = j[0].to_radians().sin_cos();
    let (sb, cb) = j[1].to_radians().sin_cos();
    [sb, -sa * cb, ca * cb]
}

/// The angle (deg) between the tool axes of two joint poses.
fn axis_change(from: [f64; 2], to: [f64; 2]) -> f64 {
    let (u, v) = (chain_axis(from), chain_axis(to));
    let dot = u[0] * v[0] + u[1] * v[1] + u[2] * v[2];
    dot.clamp(-1.0, 1.0).acos().to_degrees()
}

impl Chain {
    /// The refusal of joints that leave a tilt rotary's travel, in the
    /// post's words. None on a machine without the pair.
    #[must_use]
    pub fn travel_refusal(&self, joints: [f64; 3]) -> Option<String> {
        let (ra, rb) = self.pair.as_ref()?;
        [(ra, joints[0]), (rb, joints[1])].into_iter().find_map(|(r, v)| {
            let (lo, hi) = r.travel?;
            let w = word(r, v);
            (!(lo..=hi).contains(&w))
                .then(|| format!("tilted move commands {} {w} deg, outside rotary travel {lo}..{hi} deg", r.name))
        })
    }

    /// The joint angles for the pose-law `letters` (deg), chosen from the
    /// `held` joints [A, B] of the last leaning pose (None: nothing held
    /// in this section). `cut`: the pose ends a feed move.
    ///
    /// The rule (#4417):
    /// 1. Away from B = +-90 a pose has two solutions, 180 deg apart in A.
    ///    With nothing held, take the first inside the travel (principal
    ///    first). With angles held, take the one nearest to them.
    /// 2. At B = +-90 any A gives the same axis: keep the held A.
    /// 3. When no solution is inside the travel, keep the principal one
    ///    so that the travel refusal names it.
    /// 4. A cut that turns a rotary more than [`CUT_TURN_MAX`] past the
    ///    change of its tool axis has no continuous branch: `broken`
    ///    names the two poses.
    ///
    /// # Errors
    /// A chain whose joints cannot be solved, in the post's words.
    pub fn solve(&self, letters: [f64; 3], held: Option<[f64; 2]>, cut: bool) -> Result<Step, String> {
        let same = |joints| Step { joints, letters: true, held, broken: None };
        let Some((ra, rb)) = &self.pair else { return Ok(same(letters)) };
        if !letters.iter().all(|angle| angle.is_finite()) {
            return Err("tilted move has a non-finite pose angle".into());
        }
        // Use the same input that the post reads after serialization.
        let [a, b, c] = letters.map(lattice_angle);
        for (r, v, k, axis) in [(ra, a, 0, "X"), (rb, b, 1, "Y")] {
            if v.abs() > DUST && r.direction[k] < 0.0 {
                return Err(format!(
                    "tilted move turns rotary {}, stated along -{axis} in a two-rotary tilt chain - the post writes the pose angle unnegated, so the machine would turn the other way",
                    r.name
                ));
            }
        }
        let one_turn = a.abs() <= DUST || b.abs() <= DUST;
        if a.abs() <= DUST && b.abs() <= DUST {
            return Ok(same([a, b, c])); // upright: no branch to choose
        }
        match tilt_nest(ra, rb) {
            TiltNest::Letters => return Ok(same([a, b, c])),
            TiltNest::Unstated if one_turn => return Ok(same([a, b, c])),
            TiltNest::Unstated => {
                return Err("tilted move turns A and B - the machine file does not state which of the two rotaries carries the other, so their joint angles are unknown".to_owned());
            }
            TiltNest::AOuter if c.abs() > DUST => {
                if one_turn {
                    return Ok(same([a, b, c]));
                }
                return Err("tilted move turns A, B and C on a chain where A is the outer rotary - the joint angles of that pose are not solved".to_owned());
            }
            TiltNest::AOuter => {}
        }
        let first = principal(a, b);
        let singular = (first[1].abs() - 90.0).abs() < 5e-4;
        let candidates: Vec<[f64; 2]> = if singular {
            // Any A gives the tool axis of B = +-90: keep the held A.
            vec![[held.map_or(first[0], |h| h[0]), first[1]]]
        } else {
            vec![first, [lattice_angle(wrap(first[0] + 180.0)), lattice_angle(wrap(180.0 - first[1]))]]
        };
        let fits: Vec<[f64; 2]> = candidates.iter().copied().filter(|j| in_travel(ra, j[0]) && in_travel(rb, j[1])).collect();
        let turn = |j: &[f64; 2], h: &[f64; 2]| (j[0] - h[0]).abs() + (j[1] - h[1]).abs();
        let chosen = match (held, fits.first()) {
            (_, None) => first,
            (None, Some(j)) => *j,
            (Some(h), Some(j)) => fits.iter().copied().fold(*j, |best, x| if turn(&x, &h) < turn(&best, &h) { x } else { best }),
        };
        let broken = held.filter(|_| cut).and_then(|h| {
            let (da, db) = ((chosen[0] - h[0]).abs(), (chosen[1] - h[1]).abs());
            let (letter, deg) = if da >= db { ("A", da) } else { ("B", db) };
            (deg > CUT_TURN_MAX + axis_change(h, chosen) + 1e-9).then(|| {
                format!(
                    "tilted cut has no continuous A/B joint branch inside the rotary travel from A{} B{} to A{} B{} - rotary {letter} would turn {} deg inside the cut",
                    h[0],
                    h[1],
                    chosen[0],
                    chosen[1],
                    lattice_angle(deg)
                )
            })
        });
        Ok(Step { joints: [chosen[0], chosen[1], c], letters: false, held: Some(chosen), broken })
    }
}
