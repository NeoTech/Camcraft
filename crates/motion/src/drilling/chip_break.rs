//! The chip-break hop of the Peck cycle's chain (#9295): the stated
//! retract, or the hop the chain has always shown when none is stated.
//!
//! Provenance: our own law over the chip-break peck of the public RS-274
//! vocabulary (G73) and general machining practice. No vendor material.
//!
//! The law, with the depth `t` a peck has reached, the R plane `r_z`, the
//! bottom and the hop H ([`crate::cl::ChipBreak::hop`]):
//! 1. After each peck but the last the tool rapids up to `min(t + H, r_z)`:
//!    never above the R plane, and above the depth it has just cut (H is
//!    above zero by the door below).
//! 2. A stated H is refused by name when it is not above zero, not finite,
//!    or under the posted resolution, and on a cycle other than Peck or
//!    Auto (a stated number that no chain reads must not ride along).
//! 3. A stated H that is not less than the hole's travel from R to the
//!    bottom is refused at that hole: every hop would end at R, which is
//!    the Deep cycle.
//! 4. A canned hole right before a hole with a stated H on the same axis is
//!    posted as plain moves too ([`crate::cl::plain_holes`]). Plain moves make
//!    no dwell, so with a stated dwell that hole is refused by name: the dwell
//!    is never dropped, and neither is a hole.
//! 5. With a retract stated the path opens with three rapids over its first
//!    hole: down to R (the builder's own, stated also where it has no length,
//!    [`crate::cl::PathBuilder::approached`]), up to a height over R, and back
//!    down to R. The first is the approach that the path has with no retract
//!    stated, so the way to the hole does not change. The other two are for the
//!    post: it writes where a move ends and leaves out a word that repeats the
//!    height it believes the tool has. After a canned cycle that returns to the
//!    initial level (G98) out of a height that the program never stated, a post
//!    can believe R while the tool stands at the tool change height, and one
//!    rapid to R loses its Z word: the first peck would be fed from up there.
//!    After the first rapid each post believes R, so it writes the height and
//!    then R. The height is the clearance plane, or R + [`HOP_OVER`] where that
//!    is higher; on the machine it is what fits ([`ZRoom`]). When the Z travel
//!    leaves nothing over R the operation is refused by name.

use super::hole::{CycleChoice, CycleParams};
use crate::cl::{plain_holes, ChipBreak, Move, MoveKind, Toolpath};
use crate::geometry::Point3;
use crate::machining2d::GenError;
use crate::units::{self, Unit};

/// The generator's own door for the stated retract (law 2).
pub(super) fn door(p: &CycleParams, unit: Unit) -> Result<(), GenError> {
    if !p.chip_break.stated() {
        return Ok(());
    }
    if !matches!(p.cycle, CycleChoice::Peck | CycleChoice::Auto) {
        return Err(GenError::Invalid("a chip-break retract needs cycle Peck or Auto: clear it before changing the cycle".into()));
    }
    p.chip_break.refusal_in(unit).map_or(Ok(()), |why| Err(GenError::Invalid(why)))
}

/// Law 3 at one Peck hole (`n` is 1-based), `mouth` where the refusal points.
pub(super) fn fits(cb: &ChipBreak, r_z: f64, bottom: f64, n: usize, mouth: Point3, unit: Unit) -> Result<(), GenError> {
    cb.too_long_in(r_z - bottom, unit).map_or(Ok(()), |why| Err(GenError::invalid_at(format!("hole {n}: {why}"), mouth)))
}

/// Law 1: where the hop after a peck to `t` ends.
pub(super) fn hop_to(cb: &ChipBreak, t: f64, r_z: f64) -> f64 {
    (t + cb.hop()).min(r_z)
}

/// Law 4 over the finished path `t`: nothing is lost by a hole that is posted as plain moves.
pub(super) fn nothing_lost(t: &Toolpath) -> Result<(), GenError> {
    for (i, (c, _)) in t.cycles.iter().zip(plain_holes(&t.cycles)).enumerate().filter(|(_, (_, plain))| *plain) {
        if let Some(what) = c.lost_as_plain() {
            return Err(GenError::invalid_at(
                format!(
                    "hole {n}: it stands on the axis of hole {next}, whose stated chip-break retract is posted as plain moves, \
                     so hole {n} is posted as plain moves too and would lose {what} - set the dwell to 0, clear the chip-break \
                     retract, or drill hole {n} in an operation of its own",
                    n = i + 1,
                    next = i + 2,
                ),
                Point3::new(c.xy.x, c.xy.y, c.entry_z),
            ));
        }
    }
    Ok(())
}

/// How far over R the middle one of the opening rapids ends when the clearance plane is not that
/// far over it (law 5), mm.
pub(super) const HOP_OVER: f64 = 1.0;

/// How high a path may go on the machine, mm; `None` where the machine does not say it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ZRoom {
    /// The highest Z of the tip that the travel allows, in the path's frame.
    pub top: Option<f64>,
    /// The length of the Z slide: the highest less the lowest Z of the path.
    pub slide: Option<f64>,
    /// The highest Z that the other operations of the setup leave on the slide.
    pub others: Option<f64>,
}

impl ZRoom {
    /// The highest Z that the travel allows, infinite where it is not known.
    #[must_use]
    pub fn on_travel(&self) -> f64 {
        self.top.unwrap_or(f64::INFINITY)
    }

    /// The same with the slide, for a path whose lowest Z is `low`.
    #[must_use]
    pub fn on_both(&self, low: f64) -> f64 {
        self.slide.map_or(f64::INFINITY, |s| low + s).min(self.others.unwrap_or(f64::INFINITY)).min(self.on_travel())
    }
}

/// The least height over R of the middle one of the opening rapids: ten posted steps, a word of its
/// own on each post, mm.
fn least_over_r(unit: Unit) -> f64 {
    10.0 * ChipBreak::floor(unit)
}

/// The two lengths of the refusal where that height does not fit: the least height, and the `free`
/// mm over R, rounded down, so that a length that is too short does not read as the least height.
#[must_use]
pub fn too_little_over_r(free: f64, unit: Unit) -> [String; 2] {
    // The last digit that `units::len` writes here.
    let step = if unit == Unit::Inches { 1e-5 * units::MM_PER_INCH } else { 1e-3 };
    let down = (free.max(0.0) / step + 1e-6).floor() * step;
    [least_over_r(unit), down].map(|v| format!("{} {}", units::len(v, unit, 3), unit.suffix()))
}

/// Where the middle one of the opening rapids ends (law 5), for a path that starts at `start` and
/// may go up to `end`; `None` when less than ten posted steps are left over `r`.
#[must_use]
pub fn height_over_r(start: f64, r: f64, end: f64, unit: Unit) -> Option<f64> {
    // A hair under the end: the machine check adds the origin back, and compares exactly.
    let high = if start < r + HOP_OVER { (r + HOP_OVER).min(end - 1e-6).max(start) } else { start };
    (high - r >= least_over_r(unit) - 1e-5).then_some(high)
}

/// Law 5 over the finished path `t`. With no retract stated the path stays as it is: `main`'s
/// paths have the same want of an approach (#9651). Only the travel can refuse. The slide depends on
/// the paths of the other operations, which can be out of date here, so where it leaves nothing it
/// sets no limit: the machine check judges the program when every path is new.
pub(super) fn open_over_the_hole(p: &CycleParams, unit: Unit, room: ZRoom, t: &mut Toolpath) -> Result<(), GenError> {
    let Some(first) = t.moves.first().filter(|_| p.chip_break.stated()).copied() else { return Ok(()) };
    let (r, start) = (p.r_z, first.from);
    let at = |z: f64| Point3::new(start.x, start.y, z);
    let low = t.moves.iter().map(|m| m.to.z).fold(r, f64::min);
    let high = height_over_r(start.z, r, room.on_both(low), unit).or_else(|| height_over_r(start.z, r, room.on_travel(), unit)).ok_or_else(|| {
        let [least, free] = too_little_over_r(room.on_travel() - r, unit);
        GenError::invalid_at(
            format!(
                "a stated chip-break retract opens with a rapid of at least {least} over the R plane (Top Z), and the machine's Z travel \
                 ends {free} over it - lower the R plane, or clear the chip-break retract"
            ),
            at(r),
        )
    })?;
    let rapid = |from: Point3, to: Point3| Move::new(MoveKind::Rapid, from, to, None);
    // The builder's own rapid to R; it drops one that has no length.
    let own = usize::from(first.kind == MoveKind::Rapid);
    t.moves.splice(..own, [rapid(start, at(r)), rapid(at(r), at(high)), rapid(at(high), at(r))]);
    for c in &mut t.cycles {
        c.first_move += 3 - own;
    }
    Ok(())
}
