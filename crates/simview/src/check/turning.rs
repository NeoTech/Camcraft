//! A continuous A axis in `camcraft-sim check` (#2224, `--continuous-a`): the
//! part turns about X while the tool moves. The parser states such a line as
//! short moves in the part frame, each with its tool axis and the A words at
//! its two ends. Here each move is put back at its program words, and what no
//! check reads of a turning part is named.
//! Provenance: RS-274 / ISO 841 for the A axis; the rotation about X is the
//! textbook one, with the `cl::pose` axis `Rx(A) z` (as `frames`).

use camcraft_gcode::{AAngles, IndexedA, ParsedSection};
use camcraft_sim::cl::Move;
use camcraft_sim::geometry::Point3;
use camcraft_sim::verify::PlungeChain;

use super::frames::unturned;
use super::program::{Program, Section};
use super::report::Report;

const CHECK: &str = "continuous A";

/// The machine's A axis about X, as the command line states it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AAxis {
    pub sense: IndexedA,
    /// It also turns while the tool moves (`--continuous-a`).
    pub continuous: bool,
}

fn sense(reversed: bool, deg: f64) -> f64 {
    if reversed { -deg } else { deg }
}

fn turns(a: AAngles) -> bool {
    a.from_deg != a.to_deg
}

/// The part point `p` in the work frame, with the part at A `deg` (the word of the program).
/// Rounded to 1e-9 mm, as [`unturned`].
fn work_point(p: Point3, deg: f64, reversed: bool) -> Point3 {
    let (s, c) = sense(reversed, deg).to_radians().sin_cos();
    let snap = |v: f64| (v * 1e9).round() / 1e9;
    Point3::new(p.x, snap(p.y * c + p.z * s), snap(p.z * c - p.y * s))
}

/// `mv`, which turns A by `a`, at its program words. It has no feed: the F word of such a line is
/// not the speed of a slide.
fn at_words(mv: &Move, a: AAngles, reversed: bool) -> Move {
    let mut out = *mv;
    out.from = work_point(mv.from, a.from_deg, reversed);
    out.to = work_point(mv.to, a.to_deg, reversed);
    (out.axis, out.feed) = (None, None);
    out
}

/// Whether move `k` of `s` turns A and moves no slide.
fn only_turns(s: &ParsedSection, reversed: bool, k: usize) -> bool {
    let (Some(a), Some(mv)) = (s.a_angles.get(k), s.toolpath.moves.get(k)) else { return false };
    let at = at_words(mv, *a, reversed);
    let still = [at.to.x - at.from.x, at.to.y - at.from.y, at.to.z - at.from.z].iter().all(|d| d.abs() < 1e-6);
    turns(*a) && still
}

/// Whether the end of move `k` is unknown when its start is: the turning line has more short moves,
/// or it moves no slide.
pub(super) fn stays_unknown(s: &ParsedSection, reversed: bool, k: usize) -> bool {
    s.a_angles.get(k).is_some_and(|a| turns(*a)) && (s.move_lines.get(k + 1) == s.move_lines.get(k) || only_turns(s, reversed, k))
}

/// Take away the moves that the run cannot place at the start of the program: each turn of A before
/// the first move of a slide, and the way of that first move when it also turns A. Its end is
/// known, and it stays as a move with no length. Gives the lines of the turns.
pub(super) fn drop_unplaced(sections: &mut [ParsedSection], reversed: bool) -> Vec<usize> {
    let mut gone = Vec::new();
    for s in sections {
        let count = s.toolpath.moves.len();
        let still = (0..count).take_while(|k| only_turns(s, reversed, *k)).count();
        gone.extend(s.move_lines.iter().take(still));
        let first = s.move_lines.get(still).copied();
        let way = (still..count).take_while(|k| s.a_angles.get(*k).is_some_and(|a| turns(*a)) && s.move_lines.get(*k).copied() == first).count();
        let cut = still + way.saturating_sub(1);
        if cut > 0 {
            s.toolpath.moves.drain(..cut);
            s.move_lines.drain(..cut);
            s.a_angles.drain(..cut);
        }
        if let (Some(mv), Some(a), true) = (s.toolpath.moves.first_mut(), s.a_angles.first_mut(), way > 0) {
            let (sin, cos) = sense(reversed, a.to_deg).to_radians().sin_cos();
            a.from_deg = a.to_deg;
            mv.from = mv.to;
            mv.axis = (a.to_deg != 0.0).then_some([0.0, -sin, cos]);
        }
        if !s.toolpath.moves.is_empty() {
            break;
        }
    }
    gone.dedup();
    gone
}

/// Whether `mv`, a feed that turns A, goes down along its tool axis steeper than a ramp.
pub(super) fn feeds_down_steeply(mv: &Move) -> bool {
    let at = unturned(mv);
    let (dx, dy, down) = (at.to.x - at.from.x, at.to.y - at.from.y, at.from.z - at.to.z);
    down > 1e-6 && down > dx.hypot(dy) * PlungeChain::RAMP_LIMIT_DEG.to_radians().tan()
}

impl Section {
    /// The A words at the two ends of move `k`; `None` with no A axis.
    fn angles(&self, k: usize) -> Option<AAngles> {
        self.a_angles.get(k).copied().or(self.index_a.map(|a| AAngles { from_deg: a, to_deg: a }))
    }

    /// Whether A turns during move `k`.
    #[must_use]
    pub fn turns(&self, k: usize) -> bool {
        self.a_angles.get(k).is_some_and(|a| turns(*a))
    }

    /// The A angle (degrees, as the program states it) that move `k` is in the part frame at: the
    /// middle one, to 0.001, when A turns. `None` for a move at A0.
    #[must_use]
    pub fn on_part(&self, k: usize) -> Option<f64> {
        let a = self.angles(k)?;
        if turns(a) {
            return Some((500.0 * (a.from_deg + a.to_deg)).round() / 1000.0);
        }
        (a.to_deg != 0.0).then_some(a.to_deg)
    }

    /// The first A angle that a move of this section is cut at, other than A0.
    #[must_use]
    pub fn first_on_part(&self) -> Option<f64> {
        (0..self.moves.len()).find_map(|k| self.on_part(k))
    }

    /// Move `k`, `mv`, at its program words: what the slides of the machine do.
    #[must_use]
    pub fn at_words(&self, k: usize, mv: &Move) -> Move {
        match self.a_angles.get(k) {
            Some(a) if turns(*a) => at_words(mv, *a, self.a_reversed),
            _ => unturned(mv),
        }
    }

    /// Move `k` as [`Section::at_words`], but a line that turns A as one move, at its last short
    /// move: the slides go straight through all of them. `None` at the short moves before it.
    #[must_use]
    pub fn line_at_words(&self, k: usize, mv: &Move) -> Option<Move> {
        let same = |a: usize, b: usize| self.turns(a) && self.turns(b) && self.lines.get(a) == self.lines.get(b);
        if same(k, k + 1) {
            return None;
        }
        let mut out = self.at_words(k, mv);
        let first = (0..k).rev().take_while(|j| same(*j, k)).last();
        if let Some((j, start)) = first.and_then(|j| Some((j, self.moves.get(j)?))) {
            out.from = self.at_words(j, start).from;
        }
        Some(out)
    }

    /// `skip`, and each move that is not at A0: what a check that knows no turned part leaves out.
    #[must_use]
    pub fn skip_on_part(&self) -> Vec<bool> {
        self.skip.iter().enumerate().map(|(k, skip)| *skip || self.on_part(k).is_some()).collect()
    }
}

/// Name what no check reads of a program with a continuous A axis.
pub(super) fn name_unjudged(program: &Program, r: &mut Report) {
    for line in &program.unplaced {
        r.not_judged(CHECK, &format!("line {line}: A turns before the tool has a known position: this turn is not judged"));
    }
    let lines = |want: &dyn Fn(&Section, usize) -> bool| {
        let of = |s: &Section| (0..s.a_angles.len()).filter(|k| want(s, *k)).filter_map(|k| s.lines.get(k).copied()).collect::<Vec<_>>();
        let mut all: Vec<usize> = program.sections.iter().flat_map(of).collect();
        all.sort_unstable();
        all.dedup();
        match (all.first(), all.last()) {
            (Some(a), Some(b)) if a != b => Some(format!("lines {a}-{b}: {} lines", all.len())),
            (Some(a), _) => Some(format!("line {a}: 1 line")),
            _ => None,
        }
    };
    if let Some(at) = lines(&|s, k| s.turns(k)) {
        r.not_judged(CHECK, &format!("{at} with a turn of A: the feeds, the travel of A, the fixtures and the machine model are not judged there"));
    }
    if let Some(at) = lines(&|s, k| !s.turns(k) && s.on_part(k).is_some()) {
        r.not_judged(
            CHECK,
            &format!("{at} with A held at an angle other than 0: the fixtures and the machine model are not judged there (which fixtures turn with the A axis is not known)"),
        );
    }
}
