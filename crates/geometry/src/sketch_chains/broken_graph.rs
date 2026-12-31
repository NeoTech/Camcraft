//! The joints of the open chains and of the branched pieces of a drawing, as a graph: which of
//! them go round (#10249). `broken` has the rule and the reason.
//!
//! Provenance: our own reading of the chainer's joints. A tree over the joints and the removal of
//! its leaves: any graph text; the area of a loop by Green's theorem, as in `curve`. No vendor
//! material.

use super::broken::{BrokenBy, BrokenOutline, Part, headings, wide_gap};
use super::connect::{Sets, clusters, end_point};
use super::curve::{Piece, Shape, dist, dot, sub};
use super::{Budget, ChainError, WORK_LIMIT, chain_length, dist_to_primitive, primitive_length};
use crate::drawing::Entity2D as Primitive;
use crate::geo2d::Point2;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// Two ends that stand within this distance (mm) belong together, as in `surround`.
const LINK: f64 = 1.0;
/// Two free ends that point at each other belong together within this distance (mm).
const CORNER: f64 = 5.0;
/// How much two ends point at each other: 2 is head on, 1.4 is a square corner that lacks the same
/// length of both its lines, 0 is two lines of a hatch.
const TOWARDS: f64 = 0.4;
/// The line behind a free end is at least this many times as long as the gap that it leads over.
const RUN: f64 = 3.0;
/// The same, when the gap goes back along the line: one line goes past the end of the other one, as
/// the legs of an angle go past its arc.
const PAST: f64 = 10.0;
/// A line this near to another one (mm) is that line drawn again.
const LAP: f64 = 0.05;

/// The place and the fault that the chainer names for lost pieces.
type Fault<'a> = (Point2, &'a ChainError);
/// The two ends of a gap.
type Bridge = (Point2, Point2);

/// One line between two joints, or a bridge over a gap.
struct Step {
    joints: [usize; 2],
    /// `None` for a bridge.
    part: Option<usize>,
    walk: Vec<Piece>,
    length: f64,
}

impl Step {
    fn other(&self, joint: usize) -> usize {
        self.joints[usize::from(self.joints[0] == joint)]
    }

    /// Twice the area that the step sweeps, seen from the origin, on its way out of `from`.
    fn sweeps(&self, from: usize) -> f64 {
        let area: f64 = self.walk.iter().map(Piece::area_term).sum();
        if self.joints[0] == from { area } else { -area }
    }

    /// The way that the line goes on at its end at `joint`: a unit vector out of the line.
    fn heading(&self, joint: usize) -> Option<Point2> {
        let out = if self.joints[0] == joint {
            let into = headings(self.walk.first()?).0;
            Point2::new(-into.x, -into.y)
        } else {
            headings(self.walk.last()?).1
        };
        let length = out.x.hypot(out.y);
        (length > 0.0).then(|| Point2::new(out.x / length, out.y / length))
    }

    /// The point halfway along the step.
    fn middle(&self) -> Option<Point2> {
        let mut left = self.length / 2.0;
        for piece in &self.walk {
            let curve = piece.oriented();
            let length = primitive_length(&curve);
            if left <= length && length > 0.0 {
                let part = left / length;
                return Some(match curve {
                    Primitive::Arc { center, radius, start_angle, sweep_angle } => {
                        let angle = start_angle + part * sweep_angle;
                        Point2::new(center.x + radius * angle.cos(), center.y + radius * angle.sin())
                    }
                    _ => Point2::new(piece.a.x + part * (piece.b.x - piece.a.x), piece.a.y + part * (piece.b.y - piece.a.y)),
                });
            }
            left -= length;
        }
        self.walk.last().map(|piece| piece.b)
    }
}

/// Two free ends that stand near each other.
#[derive(Clone, Copy)]
struct Ends {
    /// How much they point at each other: see [`TOWARDS`].
    towards: f64,
    /// How far apart their two ways are: 0 for two lines side by side.
    apart: f64,
    /// The gap goes back along one of the lines.
    back: bool,
}

/// Joints in boxes with a side of `reach`: the joints near a joint stand in the nine boxes round it.
struct Near<'a> {
    places: &'a [Point2],
    reach: f64,
    boxes: BTreeMap<(i64, i64), Vec<usize>>,
}

impl<'a> Near<'a> {
    fn new(places: &'a [Point2], joints: impl Iterator<Item = usize>, reach: f64) -> Self {
        let mut near = Self { places, reach, boxes: BTreeMap::new() };
        for joint in joints {
            near.boxes.entry(near.cell(joint)).or_default().push(joint);
        }
        near
    }

    fn cell(&self, joint: usize) -> (i64, i64) {
        let at = self.places[joint];
        ((at.x / self.reach).floor() as i64, (at.y / self.reach).floor() as i64)
    }

    /// The other joints within the reach of `joint`, with their distances.
    fn of(&self, joint: usize, budget: &mut Budget) -> Result<Vec<(usize, f64)>, ChainError> {
        let (x, y) = self.cell(joint);
        let mut out = Vec::new();
        for (dx, dy) in (-1..=1).flat_map(|dx| (-1..=1).map(move |dy| (dx, dy))) {
            let Some(near) = self.boxes.get(&(x + dx, y + dy)) else { continue };
            budget.spend(near.len())?;
            let gaps = near.iter().filter(|&&other| other != joint).map(|&other| (other, dist(self.places[joint], self.places[other])));
            out.extend(gaps.filter(|(_, gap)| *gap <= self.reach));
        }
        Ok(out)
    }
}

/// The open chains and the branched pieces, with their joints.
#[derive(Default)]
pub(super) struct Graph<'a> {
    /// Each part with its layer, and with the place and the fault that the chainer names.
    parts: Vec<(&'a str, Option<Fault<'a>>, Part)>,
    steps: Vec<Step>,
}

impl<'a> Graph<'a> {
    pub fn add(&mut self, layer: &'a str, error: Option<Fault<'a>>, part: Part) -> Result<(), ChainError> {
        for walk in &part.walks {
            let pieces = walk.iter().map(|s| Piece::from_primitive(s.primitive, &s.curve)).collect::<Result<Vec<_>, _>>()?;
            let length = chain_length(walk);
            self.steps.push(Step { joints: [0; 2], part: Some(self.parts.len()), walk: pieces, length });
        }
        self.parts.push((layer, error, part));
        Ok(())
    }

    pub fn read(mut self, tol: f64) -> Result<Vec<BrokenOutline>, ChainError> {
        let mut out = Vec::new();
        let mut budget = Budget(WORK_LIMIT);
        let ends = |s: &Step| Some((0, Piece::line(s.walk.first()?.a, s.walk.last()?.b)));
        let lines: Vec<(usize, Piece)> = self.steps.iter().filter_map(ends).collect();
        let joints = clusters(&lines, tol, &mut budget)?.members;
        for (joint, ends) in joints.iter().enumerate() {
            for &end in ends {
                self.steps[end / 2].joints[end % 2] = joint;
            }
        }
        let places: Vec<Point2> = joints.iter().filter_map(|ends| end_point(&lines, *ends.first()?)).collect();
        let bridges = self.bridges(&places, &mut budget)?;
        self.steps.extend(bridges);
        let round = in_a_loop(places.len(), &self.steps, &mut budget)?;

        // Loops that meet are one outline.
        let mut sets = Sets::new(places.len());
        let in_loop = || self.steps.iter().zip(&round).filter(|(_, round)| **round).map(|(step, _)| step);
        for step in in_loop() {
            sets.union(step.joints[0], step.joints[1]);
        }
        let mut outlines: BTreeMap<usize, (BTreeSet<usize>, Vec<Bridge>)> = BTreeMap::new();
        for step in in_loop() {
            let (parts, bridges) = outlines.entry(sets.find(step.joints[0])).or_default();
            match step.part {
                Some(part) => {
                    parts.insert(part);
                }
                None => bridges.extend(step.walk.iter().map(|p| (p.a, p.b))),
            }
        }
        // A lost part can hold two loops that do not meet: its lines are read one time.
        let mut used = BTreeSet::new();
        for (parts, bridges) in outlines.into_values() {
            let fresh: Vec<usize> = parts.into_iter().filter(|&p| used.insert(p)).collect();
            out.extend(self.outline(&fresh, bridges));
        }
        for (i, (_, _, part)) in self.parts.iter().enumerate() {
            if let (Some(_), [walk], false) = (part.chain, part.walks.as_slice(), used.contains(&i))
                && let Some(gap) = wide_gap(walk)
            {
                out.extend(self.outline(&[i], vec![gap]));
            }
        }
        Ok(out)
    }

    /// The steps from each free end to the joints within [`LINK`], and between two free ends within
    /// [`CORNER`] that point at each other.
    fn bridges(&self, places: &[Point2], budget: &mut Budget) -> Result<Vec<Step>, ChainError> {
        let at_joint = steps_at(places.len(), &self.steps);
        // How far the line behind a free end goes to the next branch, or to its other end.
        let run = |joint: usize| -> Option<f64> {
            let [mut step] = *at_joint[joint].as_slice() else { return None };
            let (mut from, mut length) = (joint, 0.0);
            for _ in 0..self.steps.len() {
                length += self.steps[step].length;
                from = self.steps[step].other(from);
                match *at_joint[from].as_slice() {
                    [p, q] if p != q => step = if p == step { q } else { p },
                    _ => break,
                }
            }
            Some(length)
        };
        let runs: Vec<Option<f64>> = (0..places.len()).map(run).collect();
        let bridge = |a: usize, b: usize| {
            Step { joints: [a, b], part: None, walk: vec![Piece::line(places[a], places[b])], length: dist(places[a], places[b]) }
        };
        let mut out = Vec::new();
        let mut linked = vec![false; places.len()];
        let all = Near::new(places, 0..places.len(), LINK);
        for (joint, own) in runs.iter().enumerate() {
            let Some(own) = *own else { continue };
            for (other, gap) in all.of(joint, budget)? {
                let ends = if runs[other].is_some() { self.towards(&at_joint, joint, other, places) } else { None };
                // Two lines of a hatch end near each other and do not lead to each other.
                let beside = ends.is_some_and(|e| e.apart < TOWARDS);
                let times = if ends.is_some_and(|e| e.back) { PAST } else { RUN };
                if beside || self.is_arrowhead(&at_joint[joint], &at_joint[other]) || times * gap > own.min(runs[other].unwrap_or(own)) {
                    continue;
                }
                (linked[joint], linked[other]) = (true, true);
                // Between two free ends, one bridge is enough.
                if runs[other].is_none() || other > joint {
                    out.push(bridge(joint, other));
                }
            }
        }
        // A wide corner: each of the two ends is the nearest one that the other points at.
        let free = Near::new(places, (0..places.len()).filter(|&j| runs[j].is_some() && !linked[j]), CORNER);
        let mut next: BTreeMap<usize, usize> = BTreeMap::new();
        for (joint, own) in runs.iter().enumerate().filter(|(joint, _)| !linked[*joint]) {
            let Some(own) = *own else { continue };
            let leads = |&(other, gap): &(usize, f64)| {
                RUN * gap <= own.min(runs[other].unwrap_or(0.0)) && !self.is_arrowhead(&at_joint[joint], &at_joint[other])
                    && self.towards(&at_joint, joint, other, places).is_some_and(|e| e.towards >= TOWARDS)
            };
            let nearest = free.of(joint, budget)?.into_iter().filter(leads).min_by(|a, b| a.1.total_cmp(&b.1));
            next.extend(nearest.map(|(other, _)| (joint, other)));
        }
        out.extend(next.iter().filter(|(a, b)| a < b && next.get(*b) == Some(*a)).map(|(&a, &b)| bridge(a, b)));
        Ok(out)
    }

    /// How the free ends at `a` and `b` stand to each other.
    fn towards(&self, at_joint: &[Vec<usize>], a: usize, b: usize, places: &[Point2]) -> Option<Ends> {
        let heading = |joint: usize| self.steps[*at_joint[joint].first()?].heading(joint);
        let (from, to, between) = (heading(a)?, heading(b)?, sub(places[b], places[a]));
        let (gap, ways) = (between.x.hypot(between.y), sub(from, to));
        (gap > 0.0).then(|| Ends {
            towards: dot(ways, between) / gap,
            apart: ways.x.hypot(ways.y),
            back: dot(from, between) < -0.95 * gap || dot(to, between) > 0.95 * gap,
        })
    }

    /// Whether two free ends, each with its one step, are those of two straight strokes that meet.
    fn is_arrowhead(&self, a: &[usize], b: &[usize]) -> bool {
        let ([a], [b]) = (a, b) else { return false };
        let (p, q) = (&self.steps[*a], &self.steps[*b]);
        let strokes = if a == b { p.walk.len() } else { p.walk.len() + q.walk.len() };
        let straight = p.walk.iter().chain(&q.walk).all(|piece| piece.shape == Shape::Line);
        strokes == 2 && straight && p.joints.iter().any(|joint| q.joints.contains(joint))
    }

    fn outline(&self, parts: &[usize], bridges: Vec<Bridge>) -> Option<BrokenOutline> {
        let of = || parts.iter().map(|&p| &self.parts[p]);
        let &(layer, _, ref part) = of().next()?;
        let wide = |(a, b): &Bridge| dist(*a, *b);
        let lost = of().find_map(|(_, error, _)| *error);
        let (at, by) = match (lost, bridges.iter().max_by(|p, q| wide(p).total_cmp(&wide(q)))) {
            (Some((at, error)), _) => (at, BrokenBy::Lost(error.clone())),
            (_, Some(&(a, b))) => (a, BrokenBy::Gap(a, b)),
            _ => (part.walks.first()?.first()?.start, BrokenBy::Layers),
        };
        let parts = of().map(|(.., part)| part.clone()).collect();
        Some(BrokenOutline { layer: layer.to_owned(), at, by, parts, bridges })
    }
}

/// The steps that end at each joint.
fn steps_at(joints: usize, steps: &[Step]) -> Vec<Vec<usize>> {
    let mut out = vec![Vec::new(); joints];
    for (i, step) in steps.iter().enumerate() {
        for joint in step.joints {
            out[joint].push(i);
        }
    }
    out
}

/// Whether each step is in a loop, or between two loops: it is left when the steps to a joint with
/// no other step are taken off, again and again. A loop that only goes back over its own lines, as
/// one line that is drawn two times, goes round nothing: the step that closes it is taken off too.
fn in_a_loop(joints: usize, steps: &[Step], budget: &mut Budget) -> Result<Vec<bool>, ChainError> {
    let at_joint = steps_at(joints, steps);
    let mut left = vec![true; steps.len()];
    // A tree over the joints: the step to each joint, its depth, and the area swept on the way.
    let mut tree: Vec<Option<(Option<usize>, usize, f64)>> = vec![None; joints];
    for root in 0..joints {
        if tree[root].is_some() {
            continue;
        }
        tree[root] = Some((None, 0, 0.0));
        let mut next = VecDeque::from([root]);
        while let Some(joint) = next.pop_front() {
            let Some((up, depth, area)) = tree[joint] else { continue };
            for &i in &at_joint[joint] {
                let far = steps[i].other(joint);
                let swept = area + steps[i].sweeps(joint);
                let Some((_, _, there)) = tree[far] else {
                    tree[far] = Some((Some(i), depth + 1, swept));
                    next.push_back(far);
                    continue;
                };
                // Closes a loop. One of no area can still cross itself, so its lines are read.
                if up == Some(i) || !left[i] || (swept - there).abs() > LAP * LAP.max(steps[i].length) {
                    continue;
                }
                let lap = lap(&tree, steps, i);
                budget.spend(lap.len().saturating_mul(lap.len()))?;
                left[i] = !lap.iter().all(|&s| is_drawn_again(steps, &lap, s));
            }
        }
    }
    let mut degree: Vec<usize> = at_joint.iter().map(|all| all.iter().filter(|&&i| left[i]).count()).collect();
    let mut ends: Vec<usize> = (0..joints).filter(|&j| degree[j] == 1).collect();
    while let Some(end) = ends.pop() {
        let Some(&step) = at_joint[end].iter().find(|&&i| left[i]) else { continue };
        left[step] = false;
        for joint in steps[step].joints {
            degree[joint] = degree[joint].saturating_sub(1);
            if degree[joint] == 1 {
                ends.push(joint);
            }
        }
    }
    Ok(left)
}

/// The loop that the step `closing` closes in `tree`.
fn lap(tree: &[Option<(Option<usize>, usize, f64)>], steps: &[Step], closing: usize) -> Vec<usize> {
    let mut out = vec![closing];
    let [mut a, mut b] = steps[closing].joints;
    while a != b {
        let depth = |joint: usize| tree[joint].map_or(0, |(_, depth, _)| depth);
        let low = if depth(a) >= depth(b) { &mut a } else { &mut b };
        let Some((Some(up), ..)) = tree[*low] else { break };
        out.push(up);
        *low = steps[up].other(*low);
    }
    out
}

/// Whether the middle of the step `s` lies on another step of `lap`.
fn is_drawn_again(steps: &[Step], lap: &[usize], s: usize) -> bool {
    steps[s].middle().is_none_or(|p| {
        let others = lap.iter().filter(|&&other| other != s);
        others.flat_map(|&other| &steps[other].walk).any(|piece| dist_to_primitive(p, &piece.oriented()) <= LAP)
    })
}
