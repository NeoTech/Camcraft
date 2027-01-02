//! The small grip (#8587): how much of the stock a jaw or a top still holds, and the
//! warning when that is too little to hold the part.
//!
//! - **A length is read from the material at the steel**, in the frame of the jaw or of
//!   the top, never from the outermost faces of the section: a gap or a groove is no
//!   hold.
//! - **From the real edges, not from a lattice** (#9489). An uncut stock has its own
//!   surface ([`crate::held_stock::Held::near`]): between two neighbour corners of it
//!   nothing begins and nothing ends, so no contact is too narrow to be found. A stock
//!   that an operation cut has no such list: there a lattice looks ([`scan`]).
//! - **No contact passes in silence.** Steel that touches, and no length found: the
//!   warning says that the length is not known.
//! - **A round side or a corner is no small grip.** It touches in a line, and the width
//!   that a film of it has is a number of the film ([`scan::length`], #9505). The rule
//!   asks for no face that is known exactly, so it is the same for a stock that is cut.
//! - **Scrap that is cut free is no grip.** Only the held piece is read
//!   ([`crate::held_stock::Held::spans_at`]).
//!
//! Provenance: our own design over `held_stock`, with the fixture figures of
//! `accessory::chuck` and `vise_grip`.

use std::cell::OnceCell;

use super::{Finding, Level, Scene, finding};
use crate::accessory::{Accessory, chuck};
use crate::held_stock::near::Near;
use crate::held_stock::{Foot, Held, Plan, Range, TOL};
use crate::schema::Location;
use crate::vise_grip::around;

#[path = "seat_check_face.rs"]
mod face;
#[path = "seat_check_feet.rs"]
mod feet;
#[path = "seat_check_holders.rs"]
pub(super) mod holders;
#[path = "seat_check_region.rs"]
mod region;
#[path = "seat_check_round.rs"]
mod round;
#[path = "seat_check_scan.rs"]
mod scan;

pub(super) use feet::{of_feet, of_unseen_feet};

/// A grip of at most this length gets the warning, mm.
const SMALL_GRIP: f64 = 1.0;
/// More than this is no small grip: the limit, with room for the rounding of a sum.
const ENOUGH: f64 = SMALL_GRIP + 1e-6;
/// A contact is read to this length in the film, mm: a bevel or a rounded corner
/// adds to what the film has, and the flat at the face can still be a small one.
const SEEN: f64 = 2.0;
/// So far behind the outermost stock a jaw of a chuck still touches it, mm: the flats of a
/// model stand that far apart, and a shank that is thinner than its collar by more does not.
const TOUCH: f64 = 0.025;
/// The kind of a grip too small to hold the part.
pub(crate) const GRIP_SMALL: &str = "fixture_grip_small";

/// What steel that touches the stock has of it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Grip {
    /// More than [`SMALL_GRIP`], or the line of a round side or of a corner.
    Held,
    /// This length, mm.
    Small(f64),
    /// It touches, and the length is not known.
    Unread,
}

impl Grip {
    /// The grip of steel that needs each of `all`: the worst one.
    fn worst(all: impl Iterator<Item = Grip>) -> Grip {
        all.fold(Grip::Held, |worst, g| match (worst, g) {
            (Grip::Unread, _) | (_, Grip::Unread) => Grip::Unread,
            (Grip::Small(a), Grip::Small(b)) => Grip::Small(a.min(b)),
            (Grip::Held, g) | (g, Grip::Held) => g,
        })
    }
}

/// The warning on `fixture`, whose grip is `grip`; `in_the`: "in its jaws".
pub(super) fn said(s: &Scene, fixture: &str, grip: Grip, in_the: &str) -> Option<Finding> {
    let what = match grip {
        Grip::Held => return None,
        Grip::Small(left) => format!("only {left:.3} mm of the stock is still {in_the}: the grip is too small to hold the part"),
        Grip::Unread => format!("the stock touches it, and how much of the stock is still {in_the} is not known: the grip can be too small to hold the part"),
    };
    Some(finding(fixture, &s.setup, &s.held.from, Level::Unchecked, GRIP_SMALL, what))
}

/// The warnings on tops that carry the part, each with its height, its name and its
/// grip. One that has a small rest says it only when no other top at its height
/// carries the part.
pub(super) fn said_of_tops(s: &Scene, tops: &[(f64, &str, Grip)]) -> Vec<Finding> {
    let carried = |z: f64| tops.iter().any(|t| (t.0 - z).abs() <= s.held.tol && t.2 == Grip::Held);
    tops.iter().filter(|t| !carried(t.0)).filter_map(|&(_, name, grip)| said(s, name, grip, "on it")).collect()
}

/// A place where steel meets the stock: a foot in a frame, and what a contact is there.
#[derive(Clone, Copy)]
struct Contact<'a> {
    s: &'a Scene<'a>,
    plan: &'a Plan,
    foot: Foot,
    /// The heights where a contact begins and ends.
    z: Range,
    /// The heights that the material is read over, deeper than a film.
    band: Range,
    /// On a top: the material must begin at this height.
    top: Option<f64>,
}

impl Contact<'_> {
    /// Does the stock stand in the contact at this place?
    fn stands(&self, u: f64, v: f64) -> bool {
        stands_in(&self.s.held, self.plan, (self.band, self.top), (u, v))
    }

    /// The own surface of the stock where the contact is; `None` where it is not known.
    fn near(&self) -> Option<Near> {
        self.s.held.near(self.plan, [self.foot.0, self.foot.1, self.z])
    }

    /// The pieces of the contact along number `of` of the foot (0 along, 1 across),
    /// until they are `until`.
    fn pieces(&self, of: usize, until: f64) -> Vec<Range> {
        self.pieces_in(self.near().as_ref(), of, until)
    }

    /// [`Contact::pieces`] with the surface already looked up.
    fn pieces_in(&self, near: Option<&Near>, of: usize, until: f64) -> Vec<Range> {
        let ranges = [self.foot.0, self.foot.1];
        // An empty foot has no contact, and the grip says that its length is not known.
        if !ranges.into_iter().all(scan::has_length) {
            return Vec::new();
        }
        let at = |along: f64, over: f64| if of == 0 { self.stands(along, over) } else { self.stands(over, along) };
        let Some(near) = near else {
            return scan::pieces(ranges[of], ranges[1 - of], until, at);
        };
        let mut out = Vec::new();
        for (from, to) in near.lengths(of, None) {
            let mid = 0.5 * (from + to);
            let on = if self.s.held.reads_exact() {
                near.lengths(1 - of, Some((of, mid))).iter().any(|v| at(mid, 0.5 * (v.0 + v.1)))
            } else {
                // A surface with a gap has no inside: the surface itself is the contact.
                near.stands((of, mid), if self.top.is_some() { -1.0 } else { TOL })
            };
            if on {
                out.push((from, to));
                if scan::sum(&out) > until {
                    break;
                }
            }
        }
        joined(out)
    }

    /// The grip that `pieces` are. `deep(u, d)`: is there material at `u`, `d` mm
    /// behind the face of the steel?
    fn grip(&self, pieces: &[Range], deep: impl Fn(f64, f64) -> bool) -> Grip {
        let left = scan::sum(pieces);
        if left > ENOUGH {
            return Grip::Held;
        }
        let edges = self.s.held.has_surface();
        // A stock that stands on its edge on a top has no other word, where its edges are known.
        let line = |p: &Range| if edges && self.top.is_some() { scan::is_round(*p, self.s.held.tol, &deep) } else { scan::draws_back(*p, self.s.held.tol, &deep) };
        if pieces.iter().any(line) {
            Grip::Held
        } else if left > 0.0 && (self.s.held.reads_exact() || !edges) {
            Grip::Small(left)
        } else {
            Grip::Unread
        }
    }

    /// A word of the reading at the face, for a contact at a jaw that [`Contact::grip`]
    /// says nothing of.
    fn more(&self, near: Option<&Near>, deep: impl Fn(f64, f64) -> bool) -> Grip {
        let pieces = self.pieces_in(near, 0, SEEN);
        let edges = self.s.held.has_surface();
        if scan::sum(&pieces) > SEEN || (edges && !self.s.held.reads_exact()) {
            return Grip::Held;
        }
        let mut left = 0.0;
        for &p in &pieces {
            match face::more(p, self.s.held.tol, &deep) {
                Some(length) => left += length,
                None => return Grip::Held,
            }
        }
        if left > 0.0 && left <= ENOUGH { Grip::Small(left) } else { Grip::Held }
    }
}

/// [`Contact::stands`] from the parts of a contact that many threads can read.
fn stands_in(held: &Held, plan: &Plan, (band, top): (Range, Option<f64>), (u, v): (f64, f64)) -> bool {
    let (x, y) = plan.world(u, v);
    let on = |&(lo, hi): &Range| top.is_none_or(|top| lo <= top + held.tol) && hi.min(band.1) - lo.max(band.0) > TOL;
    held.spans_at(x, y).is_ok_and(|spans| spans.iter().any(on))
}

/// `pieces` in their order, with those that touch as one.
fn joined(mut pieces: Vec<Range>) -> Vec<Range> {
    pieces.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut out: Vec<Range> = Vec::new();
    for p in pieces {
        match out.last_mut() {
            Some(last) if p.0 - last.1 <= 1e-6 => last.1 = last.1.max(p.1),
            _ => out.push(p),
        }
    }
    out
}

/// What one jaw has of the stock at the heights `z`, over the width `wide` of `plan`: its
/// face is at `face` across, and the stock is `into` (1 or -1) from it. `more`: the reading
/// at the face, and not the one in the film. `kept`: the surface there, looked up one time.
fn at_jaw(s: &Scene, plan: &Plan, (z, wide): (Range, Range), (face, into): (f64, f64), kept: &OnceCell<Option<Near>>, more: bool) -> Grip {
    let far = face + into * s.held.tol;
    let c = Contact { s, plan, foot: (wide, (face.min(far), face.max(far))), z: (z.0 + TOL, z.1 - TOL), band: z, top: None };
    let deep = |u: f64, d: f64| c.stands(u, face + into * d);
    // The surface at a jaw is looked up one time for both readings.
    let near = kept.get_or_init(|| c.near()).as_ref();
    // A block that stands at an angle: `vise_grip::on_faces` answers for it.
    if more { c.more(near, deep) } else { c.grip(&c.pieces_in(near, 0, ENOUGH), deep) }
}

/// What two jaws have of the stock at the heights `z`, over the width `wide` of `plan`.
/// `on`: the faces of the stock there, which the jaws touch. Each jaw is read at its own
/// face: a wide body between the jaws, or at the other one, holds nothing at this one.
/// `tall`: the height of the stock in the jaws is judged too.
///
/// Each reading after the first one is asked only where all before it say nothing: a word
/// stays as it is, and one can only be added (#9505).
pub(super) fn of_jaws(s: &Scene, plan: &Plan, z: Range, wide: Range, on: Range, tall: bool) -> Grip {
    let jaw = |face: f64, into: f64, kept: &OnceCell<Option<Near>>, more: bool| at_jaw(s, plan, (z, wide), (face, into), kept, more);
    let kept = [OnceCell::new(), OnceCell::new()];
    let both = |more: bool| Grip::worst([jaw(on.0, 1.0, &kept[0], more), jaw(on.1, -1.0, &kept[1], more)].into_iter());
    let mut grip = both(false);
    if grip == Grip::Held {
        grip = both(true);
    }
    // Jaws that are themselves this low are made to hold so little.
    if grip == Grip::Held && tall && z.1 - z.0 > ENOUGH {
        grip = region::of_height(s, plan, z, wide, on);
    }
    grip
}

/// What the jaws of chuck `a` at `at` have, with the end of the work at the height
/// `low`: the length along the axis at the worst jaw. A jaw has what stands at it
/// anywhere over its width, so a keyway there takes nothing from it.
pub(super) fn of_chuck(s: &Scene, a: &Accessory, at: &Location, low: f64) -> Grip {
    let (jaws, wide, r) = match a {
        Accessory::ThreeJawChuck(c) => (3_u32, c.jaw_width, 0.5 * c.grip_diameter),
        Accessory::FourJawChuck(c) => (4, c.jaw_width, 0.5 * c.grip_diameter),
        // A collet closes all round.
        Accessory::ColletChuck(c) => (24, 1.0, 0.5 * c.collet_bore),
        _ => return Grip::Held,
    };
    let (Some(deep), Some(own)) = (chuck::hold_length(a), Plan::of(at)) else { return Grip::Held };
    // As far from the jaw as `other::worst_jaw` takes a round model with flats, into the work.
    let film = super::other::flats_of(a).max(s.held.tol) + TOL;
    let strip = if a.grip() == Some(chuck::Grip::Inside) { (r - s.held.tol, r + film) } else { (r - film, r + s.held.tol) };
    let window = (low, low + deep);
    // Only what is at the face of the jaw: a shank that stands back of its collar, or the
    // slope of an end, does not touch it. A word is never more than at either depth.
    let at_jaw = |plan: &Plan, us: &[f64], vs: Vec<f64>, strip: Range| -> Grip {
        let stands = |v: f64| {
            us.iter().any(|&u| {
                let (x, y) = plan.world(u, v);
                s.held.spans_at(x, y).is_ok_and(|spans| spans.iter().any(|p| p.1.min(window.1) - p.0.max(window.0) > TOL))
            })
        };
        let outward = if a.grip() == Some(chuck::Grip::Inside) { -1.0 } else { 1.0 };
        let Some(face) = face_of(vs, strip, outward, &stands) else { return Grip::Held };
        let length = |depth: f64| {
            let mut pieces: Vec<Range> = Vec::new();
            for v in [face - outward * 1e-6, face - outward * depth] {
                for &u in us {
                    let (x, y) = plan.world(u, v);
                    let Ok(spans) = s.held.spans_at(x, y) else { continue };
                    pieces.extend(spans.iter().map(|p| (p.0.max(window.0), p.1.min(window.1))).filter(|p| p.1 > p.0));
                    pieces = joined(pieces);
                    if scan::sum(&pieces) > ENOUGH {
                        return SEEN;
                    }
                }
            }
            scan::sum(&pieces)
        };
        // Where the deeper one has enough, as the flats of a star bar, there is no word.
        let all = length(TOUCH);
        let left = if all > ENOUGH { all } else { all.min(length(0.5 * TOUCH)) };
        if left > 0.0 && left <= ENOUGH { Grip::Small(left) } else { Grip::Held }
    };
    let jaw = |k: u32, more: bool| -> Option<Grip> {
        let (sin, cos) = (std::f64::consts::TAU * f64::from(k) / f64::from(jaws)).sin_cos();
        // The frame that has this jaw on its far side.
        let plan = Plan::through(own.world(0.0, 0.0), own.world(sin, -cos))?;
        let foot = (around(0.0, wide), strip);
        let mids = |all: Vec<Range>| all.iter().map(|r| 0.5 * (r.0 + r.1)).collect::<Vec<f64>>();
        let (us, vs) = match s.held.near(&plan, [foot.0, foot.1, window]) {
            // A surface with a gap: its ends are known, and what is between them is not.
            Some(_) if !s.held.reads_exact() => {
                let ends = s.held.heights(&plan, foot)?;
                let left = ends.1.min(window.1) - ends.0.max(window.0);
                return Some(if left > ENOUGH { Grip::Held } else { Grip::Unread });
            }
            Some(near) => (mids(near.lengths(0, None)), mids(near.lengths(1, None))),
            None => {
                let step = |r: Range| (0..17).map(|k| r.0 + (r.1 - r.0) * (f64::from(k) + 0.5) / 17.0).collect::<Vec<f64>>();
                (step(foot.0), step(foot.1))
            }
        };
        let mut pieces: Vec<Range> = Vec::new();
        for &u in &us {
            for &v in &vs {
                let (x, y) = plan.world(u, v);
                let Ok(spans) = s.held.spans_at(x, y) else { continue };
                pieces.extend(spans.iter().map(|p| (p.0.max(window.0), p.1.min(window.1))).filter(|p| p.1 > p.0));
                pieces = joined(pieces);
                if scan::sum(&pieces) > ENOUGH {
                    // The strip has enough. Is it all at the face of the jaw?
                    return Some(if more { at_jaw(&plan, &us, vs.clone(), foot.1) } else { Grip::Held });
                }
            }
        }
        Some(if pieces.is_empty() { Grip::Unread } else { Grip::Small(scan::sum(&pieces)) })
    };
    let all = |more: bool| Grip::worst((0..jaws).map(|k| jaw(k, more).unwrap_or(Grip::Unread)));
    // A word of the strip stays; the face of the jaws can only add one.
    match all(false) {
        Grip::Held => all(true),
        word => word,
    }
}

/// The face of a jaw over `strip`: the outermost place of `vs` that the stock stands at,
/// taken on to where it ends toward `outward`.
fn face_of(mut vs: Vec<f64>, strip: Range, outward: f64, stands: &impl Fn(f64) -> bool) -> Option<f64> {
    vs.sort_by(|a, b| (b * outward).total_cmp(&(a * outward)));
    let at = vs.iter().position(|&v| stands(v))?;
    let found = *vs.get(at)?;
    let mut out = if at == 0 { if outward > 0.0 { strip.1 } else { strip.0 } } else { *vs.get(at - 1)? };
    let mut end = found;
    if stands(out) {
        return Some(out);
    }
    for _ in 0..30 {
        let mid = 0.5 * (end + out);
        if stands(mid) { end = mid } else { out = mid }
    }
    Some(end)
}
