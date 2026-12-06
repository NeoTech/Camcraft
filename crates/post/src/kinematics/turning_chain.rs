//! The turning chain a machine file states (#1973): the rotaries that
//! turn the work, as the `.mch` tree nests them (`kinematics.default.
//! parts`, read into `AxisLimits.parent` by #1962) - a table-table
//! trunnion's A cradle carrying its C platter - with each line where the
//! machine file puts it, and the track the post runs a path along. The
//! fixture laws judge the fixed steel through it (`camcraft_sim::verify::
//! TurningChain`, filled by the app) and the index-swing clauses read the
//! work's sweep about the real A line.
//!
//! The laws:
//! - **Who is a chain.** Two work-turning rotaries (no `head` below
//!   either) where the second states the first as its `parent`. One
//!   work-turning rotary, or two that do not nest, are not a chain: the
//!   one-line laws keep them, word for word. A chain of three or more is
//!   refused as not judged, by name.
//! - **Where the lines stand.** The setup law of the 3+2 post (the
//!   machine's AC section, `assets/posts/mach4.cps`, and the solver's
//!   `work_datum = A pivot + C offset`): the WCS origin sits on the C
//!   line at the platter's centre with every joint at zero, and the A
//!   line stands at the WCS origin less the child's stated `offset` (the
//!   C centre from the A pivot). The A `pivot` itself is a machine-frame
//!   position that this frame never needs. An unstated child `offset` is
//!   named not judged - never read as zero.
//! - **Which turn** ([`Posting`]). A simultaneous section on a machine
//!   whose control has no RTCP is posted by the non-RTCP AC trunnion
//!   pass (`post::trunnion_ik`): its moves (a move that states no tool
//!   axis is upright), its entry ([`Entry`]: the pose the previous
//!   simultaneous section ended at, or the last tip of an upright
//!   section) and its options, so the track is the pass's own solution,
//!   C included where the pose stands on the C line (the pass keeps the
//!   C it holds there, or turns it before A tilts).
//!   Any other section is solved fresh, as the 3+2 post stands it: a pose
//!   along the C line leaves C free and reads at C's kinematic zero.
//! - **Which stretches.** Every solved stretch whose joints move the work
//!   off its home at either end - an inverted (-Z) pose among them. Only
//!   a stretch with every joint at home at both ends is left out: there
//!   the path frame is the machine frame.
//! - **The sign.** A command `cmd` turns the work by `s (cmd - zero)`
//!   right-handed about the stated direction, `s` +1 for `table_rh` and
//!   -1 for `tool_rh` (the solver's `forward_machine`); two links stating
//!   different conventions are named not judged.
//!
//! Provenance: rigid motion about fixed lines (Craig, "Introduction to
//! Robotics"); RS-274 / ISO 841 rotary addresses and sign senses; our own
//! `.mch` grammar (`assets/machines/AGENTS.md`). No vendor source.

use camcraft_cl::cl::{MoveKind, Toolpath};
use camcraft_geometry::geometry::Point3;

use super::math::forward_part;
use super::path::{solve_path, solve_path_from};
use super::solve::AcSolver;
use super::types::{
    AcTrunnionConfig, KinematicsError, MachinePose, PartPose, PathMove, PathOptions, RotaryAxisConfig, RotarySignConvention, SolvedMove,
};
use crate::machine::{AxisLimits, Machine, RotarySignConvention as MchSign};
use crate::post::trunnion_ik::{pass_options, same_pose};

/// A pose this close to the C line (sine of the angle) is upright: the
/// solver's own pole tolerance.
const POLE_SIN: f64 = 1e-6;
/// Chord tolerance (mm) the track's stretches keep on the part.
const CHORD_MM: f64 = 0.01;
/// A joint turn (rad) this close to a whole turn is at home.
const HOME_RAD: f64 = 1e-12;

/// What a machine states about its work-turning chain.
#[derive(Clone, Debug)]
pub enum ChainRead {
    /// No two nested work-turning rotaries: the one-line laws judge.
    None,
    /// A chain whose numbers cannot be read: why, naming the key.
    Unstated(String),
    /// The chain, ready to judge.
    Chain(Box<ChainMachine>),
}

/// A two-link chain as the machine file states it.
#[derive(Clone, Debug)]
pub struct ChainMachine {
    /// The parent (the A cradle) and the child it carries (the C platter).
    pub root: AxisLimits,
    pub child: AxisLimits,
    /// The unit directions of the two lines.
    pub root_dir: [f64; 3],
    pub child_dir: [f64; 3],
    /// The child's stated offset from the parent's pivot, mm.
    pub offset: [f64; 3],
    /// The post's solver configuration (part origin at the C centre).
    pub cfg: AcTrunnionConfig,
}

/// One line of the chain in the world frame, every joint at zero.
#[derive(Clone, Debug, PartialEq)]
pub struct ChainLine {
    /// The rotary's letter.
    pub name: String,
    /// A point on the line.
    pub origin: Point3,
    /// Its unit direction: a positive joint turns the work right-handed about it.
    pub dir: [f64; 3],
}

/// One stretch of a path move as the machine runs it: the tip and the
/// tool axis in the path frame, and the physical joint turns (radians,
/// parent first) at each end; joints move linearly between the ends.
#[derive(Clone, Debug, PartialEq)]
pub struct TrackStretch {
    /// The path move this stretch belongs to.
    pub at: usize,
    pub tip: [Point3; 2],
    pub axis: [[f64; 3]; 2],
    pub joints: [[f64; 2]; 2],
}

/// The track of a path and the machine pose its last stretch ends at
/// (the next simultaneous section's seed).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Track {
    pub stretches: Vec<TrackStretch>,
    pub end: Option<MachinePose>,
}

/// Why the solver cannot run a path on the chain.
#[derive(Clone, Debug, PartialEq)]
pub struct Refusal {
    /// The path move it stops at, when the solver names one.
    pub at: Option<usize>,
    /// The reason, without the solver's own move number.
    pub why: String,
    /// The solver's whole message.
    pub message: String,
}

/// How the post runs a section on the chain.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Posting {
    /// Solved fresh, a pose on the C line at C's kinematic zero: a 3+2
    /// index, or a section the non-RTCP pass leaves alone.
    Indexed,
    /// The non-RTCP AC trunnion pass: from where the previous section
    /// left the machine (none: the program's start), its options, C as
    /// it solves it.
    Simultaneous { entry: Option<Entry> },
}

/// Where the machine stands when a simultaneous section starts: the
/// pass's own start (`post::trunnion_ik`), carried from the section
/// before it in program order.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Entry {
    /// The last pose the pass solved: the solver starts from it.
    Solved(MachinePose),
    /// The last tool tip (program coordinates) of a section the pass
    /// left alone, with the tool upright: no seed, and the section's
    /// first move runs from this tip.
    Upright([f64; 3]),
}

fn unit(d: [f64; 3]) -> Option<[f64; 3]> {
    let n = d[0].hypot(d[1]).hypot(d[2]);
    (n.is_finite() && n > 0.0).then(|| [d[0] / n, d[1] / n, d[2] / n])
}

/// The rotary's direction: its stated vector, else its RS-274 letter's
/// (A about X, B about Y, C about Z).
fn dir_of(a: &AxisLimits) -> Option<[f64; 3]> {
    if let Some(d) = a.axis {
        return unit(d);
    }
    match a.name.trim().to_ascii_uppercase().as_str() {
        "A" => Some([1.0, 0.0, 0.0]),
        "B" => Some([0.0, 1.0, 0.0]),
        "C" => Some([0.0, 0.0, 1.0]),
        _ => None,
    }
}

/// The nested pair (parent, child) among `axes`' work-turning rotaries:
/// Ok(None) when none nest, Err when more than two rotaries turn the
/// work and some nest (a chain this reading does not judge).
fn nested<'a>(axes: impl IntoIterator<Item = &'a AxisLimits>) -> Result<Option<(&'a AxisLimits, &'a AxisLimits)>, ()> {
    let turning: Vec<&AxisLimits> = axes.into_iter().filter(|a| a.rotary && a.turns_part == Some(true)).collect();
    let pairs: Vec<(&AxisLimits, &AxisLimits)> = turning
        .iter()
        .filter_map(|c| {
            let p = c.parent.as_deref()?;
            turning.iter().find(|a| a.name == p).map(|a| (*a, *c))
        })
        .collect();
    match pairs.as_slice() {
        [] => Ok(None),
        [(r, c)] if turning.len() == 2 => Ok(Some((*r, *c))),
        _ => Err(()),
    }
}

/// Where the lines of the nested work-turning rotaries among `axes` meet,
/// in the world frame of a setup whose WCS origin is `wcs` - the one
/// point every turn of the chain keeps its distance from (the first
/// traverse's sphere, #3084). None when no two rotaries nest or the child
/// states no offset: the first traverse's own law (#3084, #3127) keeps
/// those, as before. Err (why) when a line is unknown or the lines miss.
#[must_use]
pub fn meeting_point(axes: &[AxisLimits], wcs: [f64; 3]) -> Option<Result<Point3, String>> {
    let (root, child) = nested(axes).ok().flatten()?;
    let o = child.offset?;
    let (Some(u), Some(k)) = (dir_of(root), dir_of(child)) else {
        return Some(Err(format!("{} or {} states no axis line", root.name, child.name)));
    };
    // The A line through wcs - o along u meets the C line through wcs
    // along k where the offset has no part across both (u x k).
    let n = [u[1] * k[2] - u[2] * k[1], u[2] * k[0] - u[0] * k[2], u[0] * k[1] - u[1] * k[0]];
    let nn = n[0].hypot(n[1]).hypot(n[2]);
    let miss = if nn > 1e-12 { (o[0] * n[0] + o[1] * n[1] + o[2] * n[2]).abs() / nn } else { f64::INFINITY };
    if !(miss.is_finite() && miss <= 1e-6) {
        return Some(Err(format!("the {} and {} lines do not meet", root.name, child.name)));
    }
    // The point of the C line wcs + t k on the A line: (t k + o) x u = 0.
    let (ku, ou) = (k[0] * u[0] + k[1] * u[1] + k[2] * u[2], o[0] * u[0] + o[1] * u[1] + o[2] * u[2]);
    let t = (ou * ku - (o[0] * k[0] + o[1] * k[1] + o[2] * k[2])) / (1.0 - ku * ku);
    let x = Point3::new(wcs[0] + t * k[0], wcs[1] + t * k[1], wcs[2] + t * k[2]);
    Some(if x.is_finite() { Ok(x) } else { Err("the lines meet nowhere that can be stated".into()) })
}

/// The machine's work-turning chain ([`ChainRead`]).
#[must_use]
pub fn chain_of(m: &Machine) -> ChainRead {
    let (root, child) = match nested(m.rotary_axes()) {
        Ok(None) => return ChainRead::None,
        Ok(Some(pair)) => pair,
        Err(()) => {
            return ChainRead::Unstated(format!(
                "{} turns the work on a chain of more than two rotaries, which is not judged",
                m.model
            ));
        }
    };
    let Some(offset) = child.offset else {
        return ChainRead::Unstated(format!(
            "{}'s rotary {} states no offset from {}'s pivot, so where {} stands from the work is unknown",
            m.model, child.name, root.name, root.name
        ));
    };
    let (Some(root_dir), Some(child_dir)) = (dir_of(root), dir_of(child)) else {
        return ChainRead::Unstated(format!("{} states no axis vector for {} or {}", m.model, root.name, child.name));
    };
    let (rs, cs) = (m.effective_sign_convention(Some(root)), m.effective_sign_convention(Some(child)));
    if rs != cs {
        return ChainRead::Unstated(format!(
            "{}'s rotaries {} and {} state different sign conventions",
            m.model, root.name, child.name
        ));
    }
    let rotary = |a: &AxisLimits, d: [f64; 3]| RotaryAxisConfig {
        name: a.name.clone(),
        axis: d,
        travel: a.travel,
        zero_offset_deg: a.zero_offset.unwrap_or(0.0),
        rollover: a.rollover.unwrap_or(false),
        // The machine-level `sign` below: the two links state the same one.
        sign: None,
    };
    let cfg = AcTrunnionConfig {
        a: rotary(root, root_dir),
        c: rotary(child, child_dir),
        a_pivot: [0.0; 3],
        c_offset: offset,
        work_datum: offset,
        sign: match rs {
            MchSign::TableRh => RotarySignConvention::TableRightHand,
            MchSign::ToolRh => RotarySignConvention::ToolRightHand,
        },
        ..AcTrunnionConfig::default()
    };
    if let Err(e) = AcSolver::new(&cfg) {
        return ChainRead::Unstated(format!("{}'s {}-{} chain cannot be solved: {e}", m.model, root.name, child.name));
    }
    ChainRead::Chain(Box::new(ChainMachine { root: root.clone(), child: child.clone(), root_dir, child_dir, offset, cfg }))
}

/// Whether a physical turn `t` (rad) leaves the work at home.
fn home(t: f64) -> bool {
    t.sin().abs() <= HOME_RAD && t.cos() > 0.0
}

impl ChainMachine {
    /// The chain's lines in the world frame of a setup whose WCS origin
    /// is `wcs`, parent first: the A line at the origin less the child's
    /// offset, the C line through the origin.
    #[must_use]
    pub fn lines(&self, wcs: [f64; 3]) -> [ChainLine; 2] {
        let o = self.offset;
        [
            ChainLine {
                name: self.root.name.clone(),
                origin: Point3::new(wcs[0] - o[0], wcs[1] - o[1], wcs[2] - o[2]),
                dir: self.root_dir,
            },
            ChainLine { name: self.child.name.clone(), origin: Point3::new(wcs[0], wcs[1], wcs[2]), dir: self.child_dir },
        ]
    }

    /// The physical turn (radians, right-handed about the stated
    /// direction) a command of `deg` on link `i` makes.
    #[must_use]
    pub fn physical(&self, i: usize, deg: f64) -> f64 {
        let zero = if i == 0 { self.cfg.a.zero_offset_deg } else { self.cfg.c.zero_offset_deg };
        self.cfg.sign.factor() * (deg - zero).to_radians()
    }

    /// Whether a unit pose lies along the C line (C free).
    fn at_pole(&self, a: [f64; 3]) -> bool {
        let c = self.child_dir;
        let x = [a[1] * c[2] - a[2] * c[1], a[2] * c[0] - a[0] * c[2], a[0] * c[1] - a[1] * c[0]];
        x[0].hypot(x[1]).hypot(x[2]) <= POLE_SIN
    }

    /// The command A the first leaning move of `path` asks for (degrees),
    /// by the post's solver; 0 when nothing leans or it cannot be solved.
    #[must_use]
    pub fn first_index(&self, path: &Toolpath) -> f64 {
        let Some(a) = path.moves.iter().find_map(|m| m.axis.filter(|a| !self.at_pole(*a))) else { return 0.0 };
        AcSolver::new(&self.cfg)
            .and_then(|mut s| s.solve_pose(PartPose { tip: [0.0; 3], axis: a }, Default::default()))
            .map_or(0.0, |p| p.a_deg)
    }

    /// The track the post runs `path` (world frame, WCS origin `wcs`)
    /// along, posted as `posting` says ([`Posting`]). Err names the
    /// solver's refusal.
    pub fn track(&self, path: &Toolpath, wcs: [f64; 3], posting: Posting) -> Result<Track, String> {
        let solved = self.solve(path, wcs, posting).map_err(|r| r.message)?;
        let indexed = posting == Posting::Indexed;
        let tip = |t: [f64; 3]| Point3::new(t[0] + wcs[0], t[1] + wcs[1], t[2] + wcs[2]);
        let joints = |p: &MachinePose, axis: [f64; 3]| {
            let c = if indexed && self.at_pole(axis) { 0.0 } else { self.physical(1, p.c_deg) };
            [self.physical(0, p.a_deg), c]
        };
        let mut out = Track { stretches: Vec::with_capacity(solved.len()), end: solved.last().map(|(_, s)| s.to) };
        for (at, s) in solved {
            let j = [joints(&s.from, s.axis_from), joints(&s.to, s.axis_to)];
            if j.iter().flatten().all(|t| home(*t)) {
                continue;
            }
            out.stretches.push(TrackStretch { at, tip: [tip(s.tip_from), tip(s.tip_to)], axis: [s.axis_from, s.axis_to], joints: j });
        }
        Ok(out)
    }

    /// The post's own solution of `path` (world frame, WCS origin `wcs`)
    /// posted as `posting`: each solved move with the path move it
    /// belongs to. The track reads its joints; the machine gate (#1969)
    /// reads its poses against the travels.
    pub fn solve(&self, path: &Toolpath, wcs: [f64; 3], posting: Posting) -> Result<Vec<(usize, SolvedMove)>, Refusal> {
        let (moves, owner) = match posting {
            Posting::Indexed => self.path_moves(path, wcs),
            Posting::Simultaneous { entry } => self
                .pass_moves(path, wcs, entry)
                .map_err(|e| Refusal { at: None, why: e.clone(), message: e })?,
        };
        let solved = match posting {
            Posting::Indexed => solve_path(&self.cfg, &moves, &PathOptions::default()),
            Posting::Simultaneous { entry } => {
                let seed = match entry {
                    Some(Entry::Solved(m)) => Some(m),
                    _ => None,
                };
                solve_path_from(&self.cfg, seed, &moves, &pass_options())
            }
        }
        .map_err(|e| match &e {
            KinematicsError::PathTravelLimitExceeded { source_index, source } => {
                Refusal { at: owner.get(*source_index).copied(), why: source.to_string(), message: e.to_string() }
            }
            _ => Refusal { at: None, why: e.to_string(), message: e.to_string() },
        })?;
        Ok(solved.into_iter().filter_map(|s| owner.get(s.source_index).map(|&at| (at, s))).collect())
    }

    /// The path as the solver's straight moves (arcs as their chords),
    /// each with its owner move, for a section solved fresh.
    fn path_moves(&self, path: &Toolpath, wcs: [f64; 3]) -> (Vec<PathMove>, Vec<usize>) {
        let rel = |p: Point3| [p.x - wcs[0], p.y - wcs[1], p.z - wcs[2]];
        let mut held = path.moves.first().and_then(|m| m.axis).unwrap_or([0.0, 0.0, 1.0]);
        let (mut out, mut owner) = (Vec::new(), Vec::new());
        for (i, m) in path.moves.iter().enumerate() {
            let (a0, a1) = (held, m.axis.unwrap_or(held));
            held = a1;
            let chords = m.segments3(CHORD_MM);
            let n = chords.len().max(1) as f64;
            for (k, (p, q)) in chords.iter().enumerate() {
                let lerp = |t: f64| unit([0, 1, 2].map(|j| a0[j] + (a1[j] - a0[j]) * t)).unwrap_or(a1);
                let (f, t) = (rel(*p), rel(*q));
                let (from_axis, to_axis) = (lerp(k as f64 / n), lerp((k + 1) as f64 / n));
                let retract = m.kind == MoveKind::Rapid
                    && t[2] - f[2] > 1e-6
                    && (t[0] - f[0]).hypot(t[1] - f[1]) <= 1e-6
                    && from_axis == to_axis;
                out.push(PathMove { kind: m.kind, from_tip: f, to_tip: t, from_axis, to_axis, feed: m.feed, safe_retract: retract });
                owner.push(i);
            }
        }
        (out, owner)
    }

    /// The path as the non-RTCP pass builds it (`post::trunnion_ik`): one
    /// straight move from the pose held to each move's end (an arc is
    /// refused, as the pass refuses it), from the entry's part pose when there is one, the first
    /// move kept to position the machine, a move to the pose held
    /// dropped, no safe retract. A move that states no tool axis is
    /// upright, as the pass reads it (no rotary words: A and C at zero).
    fn pass_moves(&self, path: &Toolpath, wcs: [f64; 3], entry: Option<Entry>) -> Result<(Vec<PathMove>, Vec<usize>), String> {
        const UP: [f64; 3] = [0.0, 0.0, 1.0];
        let rel = |p: Point3| [p.x - wcs[0], p.y - wcs[1], p.z - wcs[2]];
        let mut held = path.moves.first().and_then(|m| m.axis).unwrap_or(UP);
        let mut prev: Option<([f64; 3], [f64; 3])> = match entry {
            Some(Entry::Solved(m)) => {
                let p = forward_part(&self.cfg, m).map_err(|e| e.to_string())?;
                Some((p.tip, p.axis))
            }
            Some(Entry::Upright(tip)) => Some((tip, UP)),
            None => None,
        };
        let (mut out, mut owner) = (Vec::new(), Vec::new());
        for (i, m) in path.moves.iter().enumerate() {
            // The pass takes straight moves only and refuses a move with a
            // centre (`post::trunnion_ik`), so the track does too, naming
            // the move as the pass does: counted from 1 (review of #5219).
            if m.arc.is_some() {
                return Err(format!(
                    "move {} of the simultaneous 5-axis section is an arc; the non-RTCP AC trunnion pass takes straight moves only - linearize the arc or post with RTCP",
                    i + 1
                ));
            }
            let (a0, a1) = (held, m.axis.unwrap_or(UP));
            held = a1;
            let chords = m.segments3(CHORD_MM);
            let n = chords.len().max(1) as f64;
            for (k, (_, q)) in chords.iter().enumerate() {
                let axis = unit([0, 1, 2].map(|j| a0[j] + (a1[j] - a0[j]) * ((k + 1) as f64 / n))).unwrap_or(a1);
                let now = (rel(*q), axis);
                let from = match prev {
                    Some(p) if same_pose(p, now) && !out.is_empty() => continue,
                    Some(p) => p,
                    None => now,
                };
                out.push(PathMove {
                    kind: m.kind,
                    from_tip: from.0,
                    to_tip: now.0,
                    from_axis: from.1,
                    to_axis: now.1,
                    feed: m.feed,
                    safe_retract: false,
                });
                owner.push(i);
                prev = Some(now);
            }
        }
        Ok((out, owner))
    }
}
