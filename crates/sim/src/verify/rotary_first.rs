//! The first turn of a rotary operation (#9914): from the upright tool over
//! the start to the first pose of the path.
//!
//! The path has no record of that turn. [`super::rotary::rotary_hits`] and
//! [`super::rotary_turn`] start the first move on its own pose. A post that
//! writes the pose under tool centre point control goes to the target X/Y at
//! the clearance height with the rotaries at zero. Then one rapid takes Z
//! down and turns the rotaries. With a first pose near B180 the tool goes
//! through the bar on that rapid.
//!
//! X and Y stand still. The control moves Z, A and B in proportion, or each
//! at its own rapid rate, and then the first one that is there waits. An axis
//! whose rate the machine does not state can be at any place while the others
//! move, so each such place is read ([`turn_ways`]). A turn that cannot be
//! read to its end is refused. Each way is read on the uncut field of the
//! rotary law: nothing is cut before the first rapid. [`FirstTurnProof`] is the
//! other reading: planes about the work that prove a turn clear (#10108).
//!
//! Provenance: the rapid of ISO 6983 (G00: the path between the ends is not
//! stated by the standard, each axis can go at its own rate), and Rodrigues'
//! rotation formula, over the field of [`super::rotary_field`] (sources cited
//! there). Our own design.

use crate::cl::tilt_chain::chain_axis;
use crate::geometry::{Point3, Triangle};

use super::probe::Cutter;
use super::rotary::{lerp, pose, RotaryAxis, RotaryLaw};
use super::rotary_field::Field;
use super::rotary_geom::{add_s, cross, dot, p3, sub, V3};
use super::RoundBar;

#[path = "rotary_first_hull.rs"]
mod hull;
pub use hull::FirstTurnProof;
#[path = "rotary_first_reach.rs"]
mod reach;
use reach::{Reach, Stop};

/// The largest turn between two samples, degrees (the letters' law too).
const TURN_STEP: f64 = 2.0;
/// The largest way of the far end of the tool between two samples, mm.
const SWING_STEP: f64 = 1.0;
/// A travel smaller than this is none.
const STILL: f64 = 1e-9;
/// Where a rate is not stated, one place that is read stands for the places
/// that no point of the tool is farther from than this, mm.
const PLACE: f64 = 1.0;
/// The most places of one such turn. A turn that needs more is refused.
const MOST_PLACES: usize = 1 << 16;
/// Each order of Z, A and B, one axis after the other.
const ORDERS: [[usize; 3]; 6] = [[0, 1, 2], [0, 2, 1], [1, 0, 2], [1, 2, 0], [2, 0, 1], [2, 1, 0]];

/// One way that the axes of a turn can go, in fractions 0..1 of the travels
/// of Z, A and B.
#[derive(Clone, Debug, PartialEq)]
pub enum TurnWay {
    /// From rest over each stop to the next, in proportion.
    Stops(Vec<[f64; 3]>),
    /// Each place that the axes can be at while they move. An axis with a
    /// stated rate has the time that it needs: those go together. `None` is an
    /// axis with no stated rate: it can be at any place at each time.
    Within([Option<f64>; 3]),
}

/// The first rapid of an operation, X and Y at rest.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FirstTurn {
    /// The target of the rapid: the tip at the first pose.
    pub to: Point3,
    /// The height that the rapid starts at, over the target X/Y.
    pub from_z: f64,
    /// The joints [A, B] of the first pose, degrees. The start is A0 B0.
    pub joints: [f64; 2],
    /// A is the outer factor of the chain. Else B is, and the letters of the
    /// pose law are the joints.
    pub a_outer: bool,
}

impl FirstTurn {
    /// The tool axis with the rotaries at the fractions `a` and `b`.
    fn axis(&self, a: f64, b: f64) -> V3 {
        let j = [self.joints[0] * a, self.joints[1] * b, 0.0];
        if self.a_outer { chain_axis([j[0], j[1]]) } else { pose(j, j, 0.0) }
    }

    /// The tip and the tool axis with Z, A and B at the fractions `at`.
    pub(super) fn place(&self, at: [f64; 3]) -> (Point3, V3) {
        let over = Point3::new(self.to.x, self.to.y, self.from_z);
        (lerp(over, self.to, at[0]), self.axis(at[1], at[2]))
    }

    fn finite(&self) -> bool {
        self.to.is_finite() && self.from_z.is_finite() && self.joints.iter().all(|v| v.is_finite())
    }
}

/// The ways of a turn from rest to rest. `travel` is the way of Z (mm), A and
/// B (degrees); `rates` are their rapid rates per minute, where the machine
/// states them. In proportion comes first. With each rate known, the second
/// way is each axis at its own rate. If not, the stated axes keep their rates
/// and each other axis can be at any place: first the ends of that (one axis
/// after the other), then the places between them.
#[must_use]
pub fn turn_ways(travel: [f64; 3], rates: [Option<f64>; 3]) -> Vec<TurnWay> {
    const DONE: [f64; 3] = [1.0; 3];
    let mut out = vec![TurnWay::Stops(vec![DONE])];
    let moves = travel.map(|t| t.abs() >= STILL);
    if moves.iter().filter(|m| **m).count() < 2 {
        return out; // one axis alone has one way
    }
    // The time of each axis. One that stands still needs no rate.
    let times = [0, 1, 2].map(|k| match rates[k].filter(|r| r.is_finite() && *r > 0.0) {
        _ if !moves[k] => Some(0.0),
        rate => rate.map(|r| travel[k].abs() / r),
    });
    // The stops of the stated axes, with each other axis at the fraction `at`.
    let together = |at: f64| -> Vec<[f64; 3]> {
        let mut ends: Vec<f64> = times.iter().flatten().copied().filter(|t| *t > 0.0).collect();
        ends.sort_by(f64::total_cmp);
        ends.iter().map(|t| times.map(|own| own.map_or(at, |own| if own <= *t { 1.0 } else { t / own }))).collect()
    };
    if times.iter().all(Option::is_some) {
        out.push(TurnWay::Stops(together(1.0)));
        return out;
    }
    if (0..3).filter(|k| moves[*k] && times[*k].is_some()).count() == 2 {
        // The one axis that is not stated arrives first, or starts last.
        let first = times.map(|own| if own.is_none() { 1.0 } else { 0.0 });
        out.push(TurnWay::Stops([vec![first], together(1.0)].concat()));
        out.push(TurnWay::Stops([together(0.0), vec![DONE]].concat()));
        out.push(TurnWay::Within(times));
        return out;
    }
    // One stated rate alone says nothing about the order.
    for order in ORDERS {
        let mut at = moves.map(|m| if m { 0.0 } else { 1.0 });
        let mut stops = Vec::new();
        for k in order.into_iter().filter(|k| moves[*k]) {
            at[k] = 1.0;
            stops.push(at);
        }
        let way = TurnWay::Stops(stops);
        if !out.contains(&way) {
            out.push(way);
        }
    }
    out.push(TurnWay::Within(moves.map(|m| (!m).then_some(0.0))));
    out
}

/// The stock before the first cut: its mesh, and the bar that the mesh of a
/// declared round stands for, which is read in place of the mesh (#9852).
type Stock<'a> = (Option<&'a [Triangle]>, Option<RoundBar>);

/// Why a turn is not judged.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unread {
    /// The first pose, or the time that an axis needs, is not a number.
    NotKnown,
    /// An axis has no stated rapid rate, and the places that the axes can be at
    /// are more than are read.
    TooManyPlaces,
}

/// What a first turn strikes on the work (#9914, #10282).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FirstTurnHit {
    /// Whether the part itself was struck (false means stock alone).
    pub part: bool,
    /// Whether the strike came from the spindle housing (false means the tool).
    pub housing: bool,
}

/// The work of one operation before its first cut, and the tool that comes.
pub struct FirstTurnLaw {
    field: Field,
    reach: Reach,
    law: RotaryLaw,
}

impl FirstTurnLaw {
    /// Whether each way of `turn` stays outside the cylinder that holds all
    /// the work: the cheap door before a field is built.
    /// `None`: this cannot be read.
    #[must_use]
    pub fn stays_out(turn: &FirstTurn, ways: &[TurnWay], ax: &RotaryAxis, stock: Stock<'_>, part: &[Triangle], (cutter, housing): (&Cutter, Option<(f64, f64, f64)>), law: &RotaryLaw) -> Option<bool> {
        let reach = Reach::new(ax, stock, part, cutter, law.step)?.with_housing(housing).filter(|_| readable(turn, ways))?;
        Some(ways.iter().all(|way| reach.read(turn, way, &mut |_, _| true).is_ok()))
    }

    /// The uncut field of the work.
    ///
    /// # Errors
    /// The work, the tool or the spindle housing cannot be read: the caller
    /// refuses, never passes.
    pub fn new(ax: &RotaryAxis, stock: Stock<'_>, part: &[Triangle], cutter: &Cutter, housing: Option<(f64, f64, f64)>, law: &RotaryLaw) -> Result<Self, &'static str> {
        const NO_WORK: &str = "the work about its axis cannot be read";
        if cutter.atoms().is_empty() || !(law.step.is_finite() && law.step > 0.0) {
            return Err("its tool has no shape to judge");
        }
        let field = Field::build(ax, stock.0, stock.1, part, law.cell).ok_or(NO_WORK)?;
        let reach = Reach::new(ax, stock, part, cutter, law.step).ok_or(NO_WORK)?;
        let reach = reach.with_housing(housing).ok_or("its spindle housing cannot be read")?.with_hull(stock, part);
        Ok(Self { field, reach, law: *law })
    }

    /// What goes through the work on `turn`, in one of `ways`: the part or
    /// stock alone, by the tool or the spindle housing; `None` when each way
    /// is clear.
    ///
    /// # Errors
    /// The turn cannot be read to its end: the caller refuses, never passes.
    pub fn strikes(&self, turn: &FirstTurn, ways: &[TurnWay]) -> Result<Option<FirstTurnHit>, Unread> {
        if !readable(turn, ways) {
            return Err(Unread::NotKnown);
        }
        let (tool, housing) = self.reach.atoms.split_at(self.reach.tool_atoms);
        let hit_at = |tip, axis| {
            let on_tool = self.field.check(tool, tip, axis, 0.0, self.reach.pilot, self.law.rapid_allow);
            if on_tool.is_some_and(|h| h.part) {
                return Some(FirstTurnHit { part: true, housing: false });
            }
            let on_housing = (!housing.is_empty()).then(|| self.field.check(housing, tip, axis, 0.0, 0.0, self.law.rapid_allow)).flatten();
            match (on_tool, on_housing) {
                (_, Some(h)) if h.part => Some(FirstTurnHit { part: true, housing: true }),
                (Some(_), _) => Some(FirstTurnHit { part: false, housing: false }),
                (None, Some(_)) => Some(FirstTurnHit { part: false, housing: true }),
                (None, None) => None,
            }
        };
        let mut struck: Option<FirstTurnHit> = None;
        for way in ways {
            // On a line the part is looked for behind the stock too. In the
            // places between the lines the first metal holds the post.
            let line = matches!(way, TurnWay::Stops(_));
            if !line && struck.is_some() {
                continue;
            }
            let read = self.reach.read(turn, way, &mut |tip, axis| {
                if let Some(h) = hit_at(tip, axis) {
                    struck = Some(match struck {
                        Some(prev) if prev.part && !h.part => prev,
                        Some(prev) if prev.part == h.part && !prev.housing => prev,
                        _ => h,
                    });
                }
                struck.is_some_and(|h| h.part || !line)
            });
            match read {
                Ok(()) => {}
                Err(Stop::Found) => return Ok(struck),
                Err(Stop::TooMany) => return Err(Unread::TooManyPlaces),
            }
        }
        Ok(struck)
    }

    /// The tip `to` and the tool axis `axis` turned `deg` degrees about the
    /// line of the work.
    #[must_use]
    pub fn about(&self, to: Point3, axis: V3, deg: f64) -> (Point3, V3) {
        let (s, c) = deg.to_radians().sin_cos();
        let (origin, dir) = (self.reach.origin, self.reach.dir);
        let turned = |v: V3| add_s(add_s(v.map(|x| x * c), cross(dir, v), s), dir, dot(dir, v) * (1.0 - c));
        let p = add_s(origin, turned(sub(p3(to), origin)), 1.0);
        (Point3::new(p[0], p[1], p[2]), turned(axis))
    }
}

/// Whether each number of the turn and of its ways is one.
pub(super) fn readable(turn: &FirstTurn, ways: &[TurnWay]) -> bool {
    turn.finite()
        && ways.iter().all(|way| match way {
            TurnWay::Stops(stops) => stops.iter().flatten().all(|v| v.is_finite()),
            TurnWay::Within(times) => times.iter().flatten().all(|v| v.is_finite()),
        })
}

#[cfg(test)]
#[path = "rotary_first_tests.rs"]
mod tests;
