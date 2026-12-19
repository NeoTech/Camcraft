//! Tool-pose conversion: the unit axis a move states and the RS-274
//! letter angles a stream commands.
//!
//! Provenance: RS-274 addresses A, B and C as rotations about X, Y and
//! Z (public standard); the composition order and the canonical form
//! below are ours, stated ONCE here so every consumer - the stream
//! dump, the checker's refusals, the sim's swept bands - rebuilds the
//! same vector from the same letters, never a private copy.
//!
//! Convention: `axis = Rz(C) · Ry(B) · Rx(A) · ẑ`, angles in degrees -
//! A tips toward −Y, B turns toward +X, C spins last. The canonical
//! form of a given axis keeps C at zero: `A = asin(−ay) ∈ [−90°, 90°]`
//! and `B = atan2(ax, az)`. Exact, not approximate: for a unit vector,
//! ax² + az² = cos²A, so Ry(B)·Rx(A)·ẑ reconstructs it. Commanded
//! letters are the truth once commanded: consumers rebuild the vector
//! FROM the letters and never round-trip floats back through them.

use super::Move;

/// The unit vector along `d`, or None when `d` states no direction:
/// a non-finite component, or a length under 1e-12 (float dust must
/// not be amplified into a pose). Exact inputs keep their bits: an
/// axis of [0, 0, 1] divides by a length of exactly 1.0, so the
/// prismatic case never drifts off the vertical the laws branch on.
#[must_use]
pub fn normalize_axis(d: [f64; 3]) -> Option<[f64; 3]> {
    if !d.iter().all(|x| x.is_finite()) {
        return None;
    }
    let len = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
    if len < 1e-12 {
        return None;
    }
    Some([d[0] / len, d[1] / len, d[2] / len])
}

/// True when the axis states no angle: straight up the Z column,
/// EXACTLY. The exactness is load-bearing: the dump and the sim's
/// bands take the bit-identical prismatic code path when this reads
/// true, so goldens never learn about float drift. A stated
/// [0, 0, −1] is NOT prismatic - that is the tool end-over-end, a
/// 180° B rotation, and it reads as one.
#[must_use]
pub fn is_vertical(axis: &[f64; 3]) -> bool {
    axis[0] == 0.0 && axis[1] == 0.0 && axis[2] > 0.0
}

/// The canonical letter angles (degrees) of a unit axis: [A, B, 0].
/// Meant for vectors that state a direction (from `with_axis`,
/// `set_axis` or the project lattice); two guards keep near-garbage
/// from becoming NaN: the asin clamps a vector a hair longer than
/// unit, and B reads 0 exactly where atan2 would take nothing over
/// nothing (the zero vector - every other input states something).
#[must_use]
pub fn axis_to_angles(axis: [f64; 3]) -> [f64; 3] {
    let a = (-axis[1]).clamp(-1.0, 1.0).asin().to_degrees();
    let b = if axis[0] == 0.0 && axis[2] == 0.0 {
        0.0
    } else {
        axis[0].atan2(axis[2]).to_degrees()
    };
    [a, b, 0.0]
}

/// The stated stroke of the machine's rotary letters (degrees), in the
/// program letters' own sense: `None` where the machine file states no
/// stroke for that letter. A stroke of `Some((lo, hi))` is the stroke
/// the travel check judges, turned back into program letters (a post
/// whose machine reads its words sign-flipped hands the flipped band
/// in). The walk prefers a branch that fits every stated stroke; a
/// pose with no branch inside keeps its nearest branch and is refused
/// by name by the travel check (#5013).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RotaryTravel {
    pub a: Option<(f64, f64)>,
    pub b: Option<(f64, f64)>,
}

impl RotaryTravel {
    /// No stroke stated for any letter: the walk resolves on letter
    /// travel alone, exactly as before the travel law existed.
    #[must_use]
    pub fn unstated() -> Self {
        Self::default()
    }

    /// Whether the letters `q` fit every stated stroke. Unstated is
    /// unbounded; the slack is the check's own 1e-9 so the walk and
    /// the check never disagree about a boundary word.
    #[must_use]
    fn in_stroke(&self, q: [f64; 3]) -> bool {
        let fits = |s: Option<(f64, f64)>, v: f64| s.is_none_or(|(lo, hi)| v >= lo - 1e-9 && v <= hi + 1e-9);
        fits(self.a, q[0]) && fits(self.b, q[1])
    }
}

/// The branch of `canonical` nearest the letters `held`, letter by
/// letter. `axis_to_angles` folds one axis onto two C=0 pairs, `(A, B)`
/// and `(180 - A, B + 180)`, and reads B modulo 360. A controller keeps
/// one branch and turns the short way; so do we, taking the candidate
/// with the least letter travel. `None` (no branch in play - before the
/// first posed move) keeps the canonical reading bit-for-bit, and a
/// canonical pair with a non-finite letter passes through unchanged: a
/// pose that is no direction resolves to no letters. The ONE branch
/// choice (#5013): the replay (`sim::script`), every verdict law that
/// lerps letters and the post record call this, so the letters the
/// timeline turns, the letters the laws judge and the letters the NC
/// commands are the same. Provenance: RS-274 A, B and C are independent
/// linear addresses; the pair equivalence follows from `cl::pose`'s own
/// composition.
#[must_use]
pub fn nearest_letters(canonical: [f64; 3], held: Option<[f64; 3]>) -> [f64; 3] {
    nearest_letters_in_travel(canonical, held, &RotaryTravel::unstated())
}

/// [`nearest_letters`] under a stated rotary stroke: a branch outside
/// every stated stroke is never chosen while a branch inside exists -
/// the letter travel alone would command a turn the machine cannot
/// make (#5013). When NO branch fits the stroke, the nearest branch
/// stands and the travel check refuses it by name.
#[must_use]
pub fn nearest_letters_in_travel(canonical: [f64; 3], held: Option<[f64; 3]>, travel: &RotaryTravel) -> [f64; 3] {
    let Some([ha, hb, hc]) = held else {
        return canonical;
    };
    let [a, b, c] = canonical;
    if ![a, b, c].iter().all(|x| x.is_finite()) {
        return canonical;
    }
    let distance = |q: [f64; 3]| (q[0] - ha).abs() + (q[1] - hb).abs() + (q[2] - hc).abs();
    // Each branch's turns are counted from the HELD letters, not from
    // the canonical pair: the turn of a letter nearest the held one,
    // and one turn to each side. A wrap that counts A on past any
    // multiple of 360 thus always finds its near branch (no turn back
    // and no B swing at the end of a fixed band of turns).
    let near_turn = |v0: f64, held: f64| v0 + 360.0 * ((held - v0) / 360.0).round();
    // Canonical first, so ties keep the canonical reading (strict `<`),
    // exactly as `nearest_letters` has always ordered them.
    let candidates: Vec<[f64; 3]> = [(a, b), (180.0 - a, b + 180.0)]
        .iter()
        .flat_map(|&(a0, b0)| {
            let (a0, b0) = (near_turn(a0, ha), near_turn(b0, hb));
            (-1..=1).flat_map(move |ka| {
                (-1..=1).map(move |kb| [a0 + 360.0 * f64::from(ka), b0 + 360.0 * f64::from(kb), c])
            })
        })
        .collect();
    // An in-stroke branch outranks a nearer out-of-stroke one; with no
    // in-stroke branch the nearest stands (the travel check refuses it).
    let in_stroke: Vec<[f64; 3]> = candidates.iter().copied().filter(|q| travel.in_stroke(*q)).collect();
    let mut best = None;
    let mut best_d = f64::INFINITY;
    for q in in_stroke.iter().chain(if in_stroke.is_empty() { candidates.iter() } else { [].iter() }) {
        let d = distance(*q);
        if d < best_d {
            best = Some(*q);
            best_d = d;
        }
    }
    best.unwrap_or(canonical)
}

/// The letters one move's block commands, as the walk resolved them:
/// `to` - the letters the machine holds after the block - and
/// `commanded`, whether the block writes rotary words at all. A block
/// that commands nothing (`commanded: false`) holds the letters it
/// came in on: the modal law the NC writes by (`#5013`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Step {
    pub to: [f64; 3],
    pub commanded: bool,
}

/// The branch-continuous tool POSE of every move (#5013): THE one walk
/// with the C live-tool words put down. A C word is a spindle angle,
/// not a lean - the pose law reads no axis from it - so a C-stamped
/// radial program (a live tool stands radial) keeps its tilt instead
/// of the record's vacuous upright zeros. The field laws, the radial
/// rapids, the sweep and the replay's tool orientation read this; the
/// record and the travel check read [`letters`].
#[must_use]
pub fn pose_walk(moves: &[Move], travel: &RotaryTravel) -> Vec<Step> {
    let mut bare: Vec<Move> = Vec::with_capacity(moves.len());
    bare.extend(moves.iter().map(|m| {
        let mut m = *m;
        m.rotary = None;
        m
    }));
    letters(&bare, travel)
}

/// The commanded letters of every move of one path, in order - THE one
/// walk (#5013). One state threads the path: the letters the machine
/// holds (`held`), whether any were commanded yet (`armed` - before
/// the first, a stated pose keeps its canonical letters) and whether
/// the held letters stand off zero (`tilted`). The law per move:
///
/// - a C live-tool command (`rotary`) commands `A0 B0 Cc` - the A/B
///   zeros the post writes with it - and stands the machine up;
/// - a stated axis, RAPID OR FEED ALIKE (the NC commands letters for
///   a stated-axis rapid exactly as for a stated-axis cut), commands
///   the axis's nearest in-stroke branch: the first stated pose keeps
///   its canonical letters, a later one resolves against the held
///   letters;
/// - a stated Z column commands the return-to-upright zeros when the
///   machine stands tilted, or when the path leans somewhere and
///   nothing is commanded yet (the #3300 opening zeros); otherwise it
///   states nothing and holds;
/// - a move stating no axis commands nothing - the modal hold, the
///   same read in every consumer (#5013: the NC writes no words, so
///   the machine keeps the held letters);
/// - a move that is nowhere, or whose stated axis is no direction,
///   holds too; the corrupt pose is the travel check's to refuse by
///   name, never the walk's to guess at.
///
/// The ONE state answers every consumer the same way: the post record,
/// the replay, the verdict laws, the stock chords and the machine
/// travel check read these letters, never a private walk of their own.
/// A fresh call starts at home with nothing commanded - the post's
/// per-section dump and the per-path laws start there; the replay
/// timeline threads the letters across operations and starts each
/// operation's walk here (see `sim::script`).
///
/// A C live-tool word commands the SPINDLE's angle and nothing else:
/// the tool axis is the station's own (fixed in the machine), so its
/// arm hands the A/B pose home for the record. The consumers that lerp
/// the tool's own pose - the field laws, the radial rapids, the sweep
/// and the replay's tool orientation - read [`pose_walk`] instead: the
/// same walk with the C words put down, so a C-stamped radial program
/// keeps its branch-continuous tilt (a live tool stands radial, and
/// the upright zeros are the machine's vacuous A/B words, no pose the
/// head turns through).
#[must_use]
pub fn letters(moves: &[Move], travel: &RotaryTravel) -> Vec<Step> {
    // The post's own #3300 predicate: the path states a lean somewhere
    // (a live-tool C move is a spindle angle, not a lean).
    let leans = moves.iter().any(|m| m.rotary.is_none() && m.axis.is_some_and(|a| !is_vertical(&a)));
    let mut held = [0.0f64; 3];
    let mut armed = false;
    let mut tilted = false;
    moves
        .iter()
        .map(|m| {
            let hold = || Step { to: held, commanded: false };
            if !m.is_finite() {
                return hold(); // the NonFinite law owns it; the walk stands still
            }
            if let Some(c) = m.rotary {
                held = [0.0, 0.0, c];
                armed = true;
                tilted = false;
                return Step { to: held, commanded: true };
            }
            let Some(axis) = m.axis else { return hold() };
            let Some(unit) = normalize_axis(axis) else {
                return hold(); // a stated no-direction: no letters (the check refuses it)
            };
            if is_vertical(&unit) {
                if tilted || (leans && !armed) {
                    let to = nearest_letters_in_travel([0.0; 3], armed.then_some(held), travel);
                    held = to;
                    armed = true;
                    tilted = false;
                    return Step { to, commanded: true };
                }
                return hold();
            }
            let to = nearest_letters_in_travel(axis_to_angles(unit), armed.then_some(held), travel);
            held = to;
            armed = true;
            tilted = true;
            Step { to, commanded: true }
        })
        .collect()
}

/// A cutting move the stated stroke pushed off the branch nearest the
/// held letters `from` (#5013): `to` the walk's in-stroke branch, `near`
/// the branch without the stroke. Inside a cut the in-stroke branch is
/// the far one: a turn back (an A wrap at the end of its stroke turns a
/// revolution back in one feed, the tool in the part) or a branch return
/// (a 180 deg B flip, or both letters swung the long way), so the post
/// and the machine check refuse it by name ([`turn_backs`]). A rapid
/// keeps the in-stroke preference: a stated rapid turns clear of the part.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TurnBack {
    pub index: usize,
    pub from: [f64; 3],
    pub to: [f64; 3],
    pub near: [f64; 3],
}

impl TurnBack {
    /// The refusal, in the words the post and the machine check share.
    #[must_use]
    pub fn refusal(&self) -> String {
        // The letters that turn: those the walk or the near branch moves.
        let turns: Vec<usize> = (0..3)
            .filter(|&k| (self.to[k] - self.from[k]).abs() > 1e-9 || (self.near[k] - self.from[k]).abs() > 1e-9)
            .collect();
        let word = |q: [f64; 3]| {
            turns.iter().map(|&k| format!("{}{:.3}", ["A", "B", "C"][k], q[k])).collect::<Vec<_>>().join(" ")
        };
        let (i, from, to, near) = (self.index, word(self.from), word(self.to), word(self.near));
        format!("move {i} takes the far branch inside a cut, {from} to {to}: its near branch {near} is outside the stated rotary travel - refused")
    }
}

/// Every cutting move of `steps` (the walk of `moves`, [`letters`] or
/// [`pose_walk`]) whose commanded letters lie farther from the held
/// letters than the nearest branch of the same pose: the stroke forced
/// the far branch inside the cut (#5013). The ONE rule behind the post
/// record's warning and the machine check's refusal. The turn into the
/// path's first lean (from home, or the #3300 opening zeros), a rapid
/// and a C live-tool command are never refused here.
#[must_use]
pub fn turn_backs(moves: &[Move], steps: &[Step]) -> Vec<TurnBack> {
    let mut held: Option<[f64; 3]> = None;
    let mut leaned = false;
    let mut out = Vec::new();
    for (index, (m, s)) in moves.iter().zip(steps).enumerate() {
        if !s.commanded {
            continue;
        }
        let stated = m.axis.and_then(normalize_axis);
        if let Some(from) = held.filter(|_| leaned)
            && m.kind != super::MoveKind::Rapid
            && m.rotary.is_none()
            && let Some(unit) = stated
        {
            let canonical = if is_vertical(&unit) { [0.0; 3] } else { axis_to_angles(unit) };
            let near = nearest_letters(canonical, Some(from));
            let travel = |q: [f64; 3]| (q[0] - from[0]).abs() + (q[1] - from[1]).abs() + (q[2] - from[2]).abs();
            if travel(s.to) > travel(near) + 1e-6 {
                out.push(TurnBack { index, from, to: s.to, near });
            }
        }
        held = Some(s.to);
        leaned |= m.rotary.is_none() && stated.is_some_and(|u| !is_vertical(&u));
    }
    out
}

/// The axis a commanded letter triple (degrees) holds, composed in the
/// convention above. Re-normalized - the rotation product is unit to
/// the last bit, and the vector contract says unit. None on a
/// non-finite letter (there is no direction in a NaN angle).
#[must_use]
pub fn angles_to_axis(deg: [f64; 3]) -> Option<[f64; 3]> {
    if !deg.iter().all(|x| x.is_finite()) {
        return None;
    }
    let (sa, ca) = deg[0].to_radians().sin_cos();
    let (sb, cb) = deg[1].to_radians().sin_cos();
    let (sc, cc) = deg[2].to_radians().sin_cos();
    normalize_axis([ca * sb * cc + sa * sc, ca * sb * sc - sa * cc, ca * cb])
}

/// A component this small is float dust, not a lean: the same floor the
/// frame basis ignores (`TiltedFrame`, basis version 1).
const TILT_DUST: f64 = 1e-12;

/// The rebuilt axis must lie on the asked one this closely (rad).
const TILT_LAND_RAD: f64 = 1e-9;

/// The 3+2 letters [A, B] (degrees) that stand the tool along `axis`
/// (#6918: a picked face's outward normal): the exact inverse of
/// [`angles_to_axis`] with C at zero, in the form a stored tilt keeps -
/// A in [-90, 90], B in (-180, 180]. Two rules on top of
/// [`axis_to_angles`]: a component under float dust reads as a positive
/// zero (no B of 1e-15 degrees, an axis along +-Y holds B 0 rather than
/// an angle atan2 draws from dust, and the face opposite the top reads
/// B 180, never the -180 of atan2(-0, -1)); and no letter is a negative
/// zero. None when `axis` states no direction, or when the
/// letters would not rebuild it (`angles_to_axis` of the result lies
/// off `axis` by more than 1e-9 rad): never letters that tilt the cut
/// away from what was asked.
#[must_use]
pub fn tilt_letters(axis: [f64; 3]) -> Option<[f64; 2]> {
    let n = normalize_axis(axis)?.map(|v| if v.abs() < TILT_DUST { 0.0 } else { v });
    let [a, b, _] = axis_to_angles(n);
    // + 0.0 turns a negative zero positive and leaves every other value.
    let letters = [a + 0.0, b + 0.0];
    let back = angles_to_axis([letters[0], letters[1], 0.0])?;
    let along = back[0] * n[0] + back[1] * n[1] + back[2] * n[2];
    let off = [
        back[1] * n[2] - back[2] * n[1],
        back[2] * n[0] - back[0] * n[2],
        back[0] * n[1] - back[1] * n[0],
    ];
    let miss = (off[0] * off[0] + off[1] * off[1] + off[2] * off[2]).sqrt();
    (along > 0.0 && miss <= TILT_LAND_RAD).then_some(letters)
}

#[cfg(test)]
#[path = "pose_tests.rs"]
mod tests;
