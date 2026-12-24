//! The radial field law of `Mode::Rotary` (M13): rest material read in
//! the frame a turned work offers the spindle. Every height-field law
//! of [`super::engine`] stands its columns on world Z, which is the
//! right reading for a tool that comes down from above and the wrong
//! one for a tool lying RADIAL beside a bar: the ball clears the
//! radial column outward from its tip, not the vertical one above it.
//! Here the material is a field over the developed surface - azimuth
//! `θ` and station `v` about the fitted axis - holding, per ray out of
//! the axis, the outermost radius `M(θ, v)` that still stands (the
//! stock's, the part's where no stock is stated) and the part's own
//! `P(θ, v)`, which no cut ever lowers. Material is read SOLID from the
//! axis out to `M` along each ray: a bored or off-axis stock is taken
//! fuller than it is (an over-report, never a hide).
//!
//! The path is replayed in order, each move sampled along its length
//! with the pose the machine holds there - the start on the pose held
//! coming in (the post keeps the tilt modal; a move stating nothing
//! keeps it), the end on the one it states, the letters between lerped
//! as the controller lerps them ([`crate::cl::pose`]) - or, on a machine
//! whose post re-expresses them, the rotary words that it writes
//! ([`super::rotary_pose`], #7667). A cutting
//! sample first CARVES: on every ray its flute (the ball, the flute
//! cylinder above it) enters below `M` and leaves at or beyond it,
//! `M` drops to where the flute entered - never below `P`. The same
//! carve reads the flute against `P` itself (#7575): the flute shrunk
//! by `flute_allow` entering the part on any ray - the flute more than
//! `flute_allow` deep along the face's normal, whatever the face - is a
//! [`Warning::Gouge`], whatever the pose (a lateral shift, a lean, a
//! side contact). A flute
//! buried along its ray (cut deeper than its length) carves nothing,
//! so the shank behind it meets what stands. Then the shank and
//! holder bands are checked: a band entering below `M` (less `allow`)
//! is a [`Warning::ShankHit`] - `part` when below `P` too, and the
//! finding names the spot on the standing material and the depth the
//! band's leading edge stands inside it (#6716) - and, on a
//! move that turns, the coordinated samples clean but a sample off
//! the diagonal of (path fraction x turn fraction) striking is the
//! [`Warning::SweepHit`] of law (c3): the head may arrive before or
//! after the table. A rapid carves nothing; any atom of the assembly
//! below `M` less `rapid_allow` (the op's own finish budget: a rapid
//! sliding along the skin its cuts left grazes the scallops, nothing
//! more) is a [`Warning::RapidInStock`]. One warning per move.
//!
//! Limits, stated: the field is sampled at cell centres (rays between
//! them unseen - the cell is the law's resolution), ray-mesh
//! intersection is exact, and the tool's tip shapes are read by their
//! enclosing solids when checking (a bull or point cone as its
//! cylinder) and their enclosed ones when carving (a bull's flat
//! core, a cone not at all) - both directions err toward a warning.
//! The flute read (#7575) reads the carving solids, so there it is the
//! other way: a bull's corner and a cone's flank are not judged against
//! the part, a wall is seen only where a ray falls inside the shrunk
//! flute's reach past it (up to the budget plus one pitch is missed),
//! a flute thinner than the budget plus half a pitch can pass between
//! rays, and the off-diagonal pose sweep reads no flute (decision
//! file 7575).
//!
//! The field itself (cells, carve, conviction and the spot each
//! conviction names) is [`super::rotary_field`].
//!
//! Provenance: the developed (unwrapped) surface of a turned work and
//! radial rest-material reading from public 4-axis / mill-turn CAM
//! literature; the ray geometry is [`super::rotary_geom`]'s (sources
//! cited there). Our own design; no vendor source consulted.

use crate::cl::{MoveKind, Toolpath};
use crate::geometry::{Point3, Triangle};

use super::probe::{Atom, Cutter};
use super::rotary_field::{Field, Hit};
use super::rotary_pose::{RotaryTurns, Swing, Track};
use super::types::Warning;
use super::warning::{unjudged, EnvelopeUnjudgedWhy};

/// The fitted axis of the work, in the path's own (part) frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RotaryAxis {
    pub origin: Point3,
    pub dir: [f64; 3],
}

/// How the radial field law samples and what it excuses.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RotaryLaw {
    /// Field cell edge on the material's widest skin, mm.
    pub cell: f64,
    /// Sample spacing along a move, mm.
    pub step: f64,
    /// Penetration excused for the bands, mm (the gouge tolerance).
    pub allow: f64,
    /// Penetration excused for a rapid's flute, mm (the finish budget).
    pub rapid_allow: f64,
    /// Penetration excused for a cut's flute into the part, mm (#7575:
    /// the finish budget - the cut may stand that far off the model).
    pub flute_allow: f64,
}

/// Turn fractions sampled on a move that changes pose (endpoints
/// included - the head may finish its arc before the table arrives).
const TURN_FRACS: [f64; 5] = [0.0, 0.25, 0.5, 0.75, 1.0];

/// Path fractions the off-diagonal (turn) grid samples.
const GRID_PATH: [f64; 5] = [0.2, 0.4, 0.6, 0.8, 1.0];
/// Samples per move cap (a move longer than this many steps is sampled
/// coarser, never in an unbounded loop).
const MAX_SAMPLES: usize = 2048;

/// [`rotary_hits_on`] with the pose letters as they are: the reading for
/// a machine whose chain is not known.
pub fn rotary_hits(
    path: &Toolpath,
    ax: &RotaryAxis,
    stock: Option<&[Triangle]>,
    part: &[Triangle],
    cutter: &Cutter,
    law: &RotaryLaw,
) -> Vec<Warning> {
    rotary_hits_on(&RotaryTurns::Letters, path, ax, stock, part, cutter, law)
}

/// The radial field law over one path, on a machine whose post writes
/// the words of `turns`; ascending, one warning per move. A degenerate
/// axis, field or tool fails closed (#7156): an
/// [`Warning::EnvelopeUnjudged`] naming the refusal, never a pass.
pub fn rotary_hits_on(
    turns: &RotaryTurns,
    path: &Toolpath,
    ax: &RotaryAxis,
    stock: Option<&[Triangle]>,
    part: &[Triangle],
    cutter: &Cutter,
    law: &RotaryLaw,
) -> Vec<Warning> {
    let first_cut = path.moves.iter().position(|m| m.kind != MoveKind::Rapid);
    let atoms = cutter.atoms();
    let Some(mut f) = Field::build(ax, stock, part, law.cell) else {
        return unjudged(first_cut, EnvelopeUnjudgedWhy::ScanRefused);
    };
    // #7575: a flute budget that is no number is a law that cannot judge
    // the flute, the same as a dead step (#7156's rule).
    let bad_budget = !(law.flute_allow.is_finite() && law.flute_allow >= 0.0);
    if atoms.is_empty() || !(law.step.is_finite() && law.step > 0.0) || bad_budget {
        return unjudged(first_cut, EnvelopeUnjudgedWhy::Unjudgeable);
    }
    let fl = cutter.flute_len;
    let mut out = Vec::new();
    let mut at = path.moves.first().map_or(Point3::ZERO, |m| m.from);
    // The first move starts on its own pose - the path holds
    // no record of the approach that brought the head there (the
    // post's own positioning before the first block), so no turn is
    // invented for it.
    let mut track = Track::new(turns, path.moves.first());
    for (i, m) in path.moves.iter().enumerate() {
        if !(m.from.is_finite() && m.to.is_finite()) {
            continue; // the NonFinite law owns it
        }
        let ways = track.step(m);
        let run = Run { atoms: &atoms, from: if i == 0 { m.from } else { at }, to: m.to, air: m.kind == MoveKind::Rapid, whole: i == 0, fl, law };
        // Another arc that the post may turn is judged on a copy: only the
        // first one takes standing material away (#7667).
        let others: Vec<Read> = ways.also.iter().map(|w| run.read(&mut f.clone(), w)).collect();
        let Read { hit, gouge, swept } = others.into_iter().fold(run.read(&mut f, &ways.first), Read::join);
        let air = run.air;
        match (air, hit, swept) {
            (true, Some(_), _) | (true, None, Some(_)) => out.push(Warning::RapidInStock { at: i }),
            (false, Some(h), _) => {
                // #6716: the finding names the spot and the shortfall -
                // a cell below the part's own surface where the part was
                // touched, else the worst cell the scan read.
                let spot = h.named();
                out.push(Warning::ShankHit { at: i, part: h.part, point: Some(spot.point), short_mm: spot.short_mm })
            }
            // #7575: the flute in the part. A band hit on the same move
            // keeps its named finding, in stock too (a shank or holder
            // crash outranks the gouge, which shows once it is cleared);
            // a flute gouge outranks the pose-sweep finding (all block).
            (false, None, _) if gouge => out.push(Warning::Gouge { at: i }),
            (false, None, Some(part)) => out.push(Warning::SweepHit { at: i, part }),
            _ => {}
        }
        at = m.to;
    }
    out
}

/// What one turn of one move met: a band hit on the coordinated samples,
/// the flute in the part, a band hit off them (`true`: in the part).
struct Read {
    hit: Option<Hit>,
    gouge: bool,
    swept: Option<bool>,
}

impl Read {
    fn join(self, o: Read) -> Read {
        let hit = match (self.hit, o.hit) {
            (Some(a), Some(b)) => Some(a.join(b)),
            (a, b) => a.or(b),
        };
        let swept = self.swept.max(o.swept); // none, in stock, in the part
        Read { hit, gouge: self.gouge || o.gouge, swept }
    }
}

/// One move as the law samples it, whatever way its rotaries turn.
struct Run<'a> {
    atoms: &'a [Atom],
    from: Point3,
    to: Point3,
    air: bool,
    /// Sample the start too (the path's first move).
    whole: bool,
    fl: f64,
    law: &'a RotaryLaw,
}

impl Run<'_> {
    fn read(&self, f: &mut Field, swing: &Swing) -> Read {
        let law = self.law;
        let len = dist(self.from, self.to);
        let n = ((len / law.step).ceil() as usize).max((swing.widest() / 2.0).ceil() as usize).clamp(1, MAX_SAMPLES);
        let (allow, fl) = if self.air { (law.rapid_allow, 0.0) } else { (law.allow, self.fl) };
        let mut r = Read { hit: None, gouge: false, swept: None };
        for k in usize::from(!self.whole)..=n {
            let s = k as f64 / n as f64;
            let (tip, a) = (lerp(self.from, self.to, s), swing.axis(s));
            if !self.air {
                r.gouge |= f.carve(self.atoms, tip, a, fl, law.flute_allow);
            }
            if let Some(h) = f.check(self.atoms, tip, a, fl, allow) {
                r.hit = Some(r.hit.map_or(h, |prev| prev.join(h)));
            }
        }
        if r.hit.is_none() && swing.turns() {
            for &s in &GRID_PATH {
                for &t in &TURN_FRACS {
                    let (tip, a) = (lerp(self.from, self.to, s), swing.axis(t));
                    if let Some(h) = f.check(self.atoms, tip, a, fl, allow) {
                        r.swept = Some(r.swept.unwrap_or(false) || h.part);
                    }
                }
            }
        }
        r
    }
}

fn lerp(a: Point3, b: Point3, s: f64) -> Point3 {
    Point3::new(a.x + (b.x - a.x) * s, a.y + (b.y - a.y) * s, a.z + (b.z - a.z) * s)
}

fn dist(a: Point3, b: Point3) -> f64 {
    ((b.x - a.x).powi(2) + (b.y - a.y).powi(2) + (b.z - a.z).powi(2)).sqrt()
}

#[cfg(test)]
#[path = "rotary_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "rotary_flute_tests.rs"]
mod flute_tests;

#[cfg(test)]
#[path = "rotary_pose_tests.rs"]
mod pose_tests;
