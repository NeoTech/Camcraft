//! One projected operation in program coordinates. Provenance: CamCraft's
//! Script, connector legs and position clock. This is a navigation aid.
//! The renderer and the stock verifier never consume its drawing chords.

use camcraft_app::{geometry::Point3, sim::Script};
use std::sync::{Arc, Weak};

const PAGE: usize = 1024;
const LINES: usize = 8192;
const ARC_STEPS: usize = 64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Plane {
    Xz,
    Yz,
    Xy,
}

impl Plane {
    pub(crate) fn project(self, p: Point3) -> [f64; 2] {
        match self {
            Self::Xz => [p.z, p.x],
            Self::Yz => [p.z, p.y],
            Self::Xy => [p.x, p.y],
        }
    }

    fn choose(sc: &Script, op: usize, lines: &[Line], partial: bool) -> Self {
        // Drop the axis with the least feed travel. For a paged operation
        // inspect one stable sample of the whole operation, never just the
        // current page (which might contain nothing but a vertical plunge).
        let mut lo = [f64::INFINITY; 3];
        let mut hi = [f64::NEG_INFINITY; 3];
        let mut include = |p: Point3| {
            for (i, v) in [p.x, p.y, p.z].into_iter().enumerate() {
                lo[i] = lo[i].min(v);
                hi[i] = hi[i].max(v);
            }
        };
        if partial {
            let a = sc.segs.partition_point(|s| s.op < op);
            let b = sc.segs.partition_point(|s| s.op <= op);
            let subset = sc.segs.get(a..b).unwrap_or_default();
            let stride = subset.len().div_ceil(PAGE).max(1);
            for (k, s) in subset.iter().enumerate().step_by(stride) {
                if s.feed.is_some() && s.op == op {
                    include(s.from);
                    include(s.to);
                    if s.arc.is_some() {
                        let start = (a + k).checked_sub(1).map_or(0., |j| sc.cum[j]);
                        include(sc.at(start + s.pl * 0.5).pos);
                    }
                }
            }
        } else {
            for l in lines.iter().filter(|l| !l.rapid) {
                include(l.from);
                include(l.to);
            }
        }
        let [x, y, z] = std::array::from_fn(|j| (hi[j] - lo[j]).max(0.));
        if x <= y.min(z) + 1e-8 {
            Self::Yz
        } else if y <= z + 1e-8 {
            Self::Xz
        } else {
            Self::Xy
        }
    }
}

#[derive(Default)]
pub(crate) struct Options {
    pub(crate) open: bool,
    pub(crate) plane: Option<Plane>,
    pub(crate) full: bool,
    pub(crate) layers: Layers,
    pub(crate) cache: Cache,
}

/// Layers in the small map only. A feed describes the commanded motion,
/// not proof of contact. Transfers have their own switch and clock.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Layers {
    pub(crate) feeds: bool,
    pub(crate) rapids: bool,
    pub(crate) connections: bool,
    pub(crate) points: bool,
    pub(crate) scope: Scope,
}

impl Default for Layers {
    fn default() -> Self {
        Self { feeds: true, rapids: true, connections: true, points: true, scope: Scope::All }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Scope {
    #[default]
    All,
    Past,
    Ahead,
    Active,
}

impl Line {
    /// Map the chord to the interval where the tool is translating.
    /// Split at the clock's actual tip so curved cuts also meet the cursor.
    /// A clipped endpoint is never a new programmed point.
    pub(crate) fn shown(mut self, layers: Layers, hot: Option<usize>, now: f64, tip: Point3) -> Option<Self> {
        let show = if self.connection {
            layers.connections
        } else if self.rapid {
            layers.rapids
        } else {
            layers.feeds
        };
        if !show || self.t1 <= self.t0 {
            return None;
        }
        match layers.scope {
            Scope::Active if Some(self.index) != hot => return None,
            Scope::Past if self.t0 >= now => return None,
            Scope::Ahead if self.t1 <= now => return None,
            Scope::Past if self.t1 > now => {
                self.t1 = now;
                self.to = tip;
                self.last = false;
            }
            Scope::Ahead if self.t0 < now => {
                self.t0 = now;
                self.from = tip;
                self.start = None;
            }
            _ => {}
        }
        Some(self)
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Line {
    pub(crate) from: Point3,
    pub(crate) to: Point3,
    pub(crate) index: usize,
    pub(crate) rapid: bool,
    pub(crate) connection: bool,
    pub(crate) t0: f64,
    pub(crate) t1: f64,
    pub(crate) last: bool,
    // Only actual move endpoints get point glyphs. No chord or leg is a move.
    pub(crate) start: Option<f64>,
}

pub(crate) struct Trace {
    source: Weak<Script>,
    start: usize,
    end: usize,
    feed: Option<Limits>,
    all: Option<Limits>,
    pub(crate) has_connections: bool,
    pub(crate) op: usize,
    pub(crate) partial: bool,
    pub(crate) lines: Vec<Line>,
    pub(crate) curved: bool,
    pub(crate) auto: Plane,
}

#[derive(Default)]
pub(crate) struct Cache(Option<Trace>);

/// The same boundary convention as Script::at. No marker for an invalid
/// cursor or an empty tape. At the final instant the last move owns the tip.
pub(crate) fn index(sc: &Script, at: f64) -> Option<usize> {
    let last = sc.segs.len().checked_sub(1)?;
    if !at.is_finite() || !(0.0..=sc.total).contains(&at) || sc.segs.len() != sc.cum.len() {
        return None;
    }
    Some(if at == 0. { 0 } else { sc.cum.partition_point(|&end| end <= at).min(last) })
}

impl Cache {
    pub(crate) fn get(&mut self, sc: &Arc<Script>, i: usize) -> Option<&Trace> {
        let matches = self.0.as_ref().is_some_and(|t| t.source.ptr_eq(&Arc::downgrade(sc)) && (t.start..t.end).contains(&i));
        if !matches {
            let _span = crate::frame_cost::span("view/motion_map.build");
            self.0 = Trace::build(sc, i);
        }
        self.0.as_ref()
    }
}

fn valid(p: Point3) -> bool {
    [p.x, p.y, p.z].iter().all(|v| v.is_finite())
}

fn cost(sc: &Script, index: usize) -> usize {
    sc.connector_legs(index).map_or_else(|| if sc.segs[index].arc.is_some() { ARC_STEPS } else { 1 }, |legs| legs.len().max(1))
}

/// Both the map and the isolated 3D move read this exact walk. Each
/// connector leg bends at the point used by the playback clock.
pub(super) fn append_move(sc: &Script, k: usize, lines: &mut Vec<Line>) -> Option<bool> {
    if k >= sc.segs.len() || sc.segs.len() != sc.cum.len() || cost(sc, k) > LINES {
        return None;
    }
    let seg = &sc.segs[k];
    let at = k.checked_sub(1).map_or(0., |n| sc.cum[n]);
    let until = sc.cum[k];
    if !valid(seg.from) || !valid(seg.to) || !at.is_finite() || !until.is_finite() || until < at {
        return None;
    }
    // Instant connectors have no transport interval. Do not draw
    // a fictitious selectable sweep through their endpoints.
    if until == at {
        return Some(false);
    }
    if !seg.pl.is_finite() || seg.pl < 0. {
        return None;
    }
    let connection = sc.connectors.binary_search(&k).is_ok();
    let mut from = seg.from;
    let mut t0 = at;
    let mut first = Some(at);
    let mut push = |to: Point3, offset: f64, last: bool| {
        let t1 = at + offset;
        if !valid(to) || !t1.is_finite() || t1 < t0 {
            return None;
        }
        let t1 = t1.min(until);
        if t1 > t0 {
            lines.push(Line { index: k, rapid: seg.feed.is_none(), connection, from, to, start: first.take(), last, t0, t1 });
        }
        from = to;
        t0 = t1;
        Some(())
    };
    if let Some(legs) = sc.connector_legs(k).filter(|l| !l.is_empty()) {
        let mut offset = 0.;
        for (j, leg) in legs.iter().enumerate() {
            if !leg.secs.is_finite() || leg.secs < 0. {
                return None;
            }
            offset += leg.secs;
            push(leg.to, offset, j + 1 == legs.len())?;
        }
    } else {
        if seg.arc.is_some() {
            for j in 1..ARC_STEPS {
                let offset = seg.pl * (j as f64 / ARC_STEPS as f64);
                push(sc.at((at + offset).min(until)).pos, offset, false)?;
            }
        }
        push(seg.to, seg.pl, true)?;
    }
    Some(seg.arc.is_some())
}

/// Cached program-space extents. Switching projection, seeking and
/// changing the time filter leave the framing stable.
#[derive(Clone, Copy)]
struct Limits {
    min: Point3,
    max: Point3,
}

impl Limits {
    fn of(lines: &[Line], feeds_only: bool) -> Option<Self> {
        let mut points = lines.iter().filter(|line| !feeds_only || !line.rapid).flat_map(|line| [line.from, line.to]);
        let start = points.next()?;
        let mut min = start;
        let mut max = start;
        for p in points {
            min = Point3::new(min.x.min(p.x), min.y.min(p.y), min.z.min(p.z));
            max = Point3::new(max.x.max(p.x), max.y.max(p.y), max.z.max(p.z));
        }
        Some(Self { min, max })
    }
}

impl Trace {
    pub(crate) fn extent(&self, plane: Plane, full: bool) -> Option<[[f64; 2]; 2]> {
        let limits = if full { self.all } else { self.feed.or(self.all) }?;
        Some([plane.project(limits.min), plane.project(limits.max)])
    }
}

impl Trace {
    fn build(sc: &Arc<Script>, i: usize) -> Option<Self> {
        let op = sc.segs.get(i)?.op;
        if sc.segs.len() != sc.cum.len() {
            return None;
        }
        // Keep the closest contiguous window, even for an operation made
        // entirely of arcs. Never thin a pass or invent a joining line.
        let mut start = i;
        let mut end = i + 1;
        let mut budget = LINES.checked_sub(cost(sc, i))?;
        let inside = |k: usize| sc.segs.get(k).is_some_and(|s| s.op == op);
        while end - start < PAGE {
            let before = start;
            if start > 0 && inside(start - 1) && cost(sc, start - 1) <= budget {
                start -= 1;
                budget -= cost(sc, start);
            }
            if end - start < PAGE && inside(end) && cost(sc, end) <= budget {
                budget -= cost(sc, end);
                end += 1;
            } else if before == start {
                break;
            }
        }
        let partial = (start > 0 && inside(start - 1)) || inside(end);
        let mut lines = Vec::with_capacity(LINES - budget);
        let mut curved = false;
        for k in start..end {
            curved |= append_move(sc, k, &mut lines)?;
        }
        let auto = Plane::choose(sc, op, &lines, partial);
        let feed = Limits::of(&lines, true);
        let all = Limits::of(&lines, false);
        let has_connections = lines.iter().any(|s| s.connection);
        Some(Self { source: Arc::downgrade(sc), start, end, op, partial, lines, curved, auto, feed, all, has_connections })
    }
}

#[cfg(test)]
#[path = "map/tests.rs"]
mod tests;
