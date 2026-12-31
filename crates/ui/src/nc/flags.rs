//! Navigation over NC findings. Provenance: the reader's one-based source
//! lines and the simulation segment clock. A flagged block is not an impact
//! position. Never assign one of its findings to a made-up point on a cycle.
use camcraft_app::nc_sim::{NcFinding, NcFindingKind as Kind};
use camcraft_app::sim::Script;
use std::collections::BTreeMap;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Risk {
    Contact,
    Unjudged,
    Other,
}

impl Risk {
    pub(crate) fn of(k: Kind) -> Self {
        match k {
            Kind::Gouge | Kind::RapidInPart | Kind::RapidInStock | Kind::Body | Kind::Fixture => Self::Contact,
            Kind::RapidNotJudged | Kind::PlungeNotJudged => Self::Unjudged,
            Kind::Plunge | Kind::Machine | Kind::Path | Kind::SpindleStopped => Self::Other,
        }
    }
}

pub(crate) fn label(k: Kind) -> &'static str {
    match k {
        Kind::Gouge => "Cut in target",
        Kind::RapidInPart => "Rapid in target",
        Kind::RapidInStock => "Rapid in stock",
        Kind::Body => "Shank or holder in target",
        Kind::Fixture => "Fixture contact",
        Kind::RapidNotJudged => "Rapid unjudged",
        Kind::PlungeNotJudged => "Plunge unjudged",
        Kind::Machine => "Machine limit",
        Kind::Plunge => "Plunge restriction",
        Kind::SpindleStopped => "Spindle stopped",
        Kind::Path => "Path warning",
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Mark {
    pub(crate) line: usize,
    pub(crate) time: f64,
    pub(crate) risk: Risk,
}

#[derive(Default)]
struct Block {
    findings: Vec<usize>,
    moves: usize,
    first: Option<usize>,
    time: Option<f64>,
}

/// Built once for each new read-only playback. Untimed warnings remain
/// available in Issues. The clock only knows timed block starts.
#[derive(Default)]
pub(crate) struct Flags {
    pub(crate) pause: bool,
    pub(crate) timed: Vec<Mark>,
    // Paint each class separately. A limit and a collision may land on
    // the same pixel, even when their block starts are far apart.
    bands: [Vec<f64>; 3],
    by_line: BTreeMap<usize, Block>,
    unique: BTreeMap<usize, Risk>,
}

impl Flags {
    pub(crate) fn new(findings: &[NcFinding], lines: &[Option<usize>], sc: &Script) -> Self {
        let _span = crate::frame_cost::span("nc/flags.build");
        let mut out = Self::default();
        for (id, item) in findings.iter().enumerate().filter(|(_, f)| f.line != 0) {
            out.by_line.entry(item.line).or_default().findings.push(id);
        }
        if lines.len() != sc.segs.len() || lines.len() != sc.cum.len() || out.by_line.is_empty() {
            return out;
        }
        for (i, source) in lines.iter().enumerate() {
            let Some(block) = source.and_then(|n| out.by_line.get_mut(&n)) else { continue };
            block.moves += 1;
            let t = if i == 0 { 0. } else { sc.cum[i - 1] };
            if t.is_finite() && sc.cum[i] > t && sc.cum[i] <= sc.total && sc.segs[i].pl > 0. {
                block.first.get_or_insert(i);
            }
        }
        for (&line, block) in &mut out.by_line {
            block.findings.sort_by_key(|&i| match Risk::of(findings[i].kind) {
                Risk::Contact => 0,
                Risk::Unjudged => 1,
                Risk::Other => 2,
            });
            let Some(i) = block.first else { continue };
            let time = if i == 0 { 0. } else { sc.cum[i - 1] };
            block.time = Some(time);
            let has = |kind| block.findings.iter().any(|&j| Risk::of(findings[j].kind) == kind);
            let risk = if has(Risk::Contact) {
                Risk::Contact
            } else if has(Risk::Unjudged) {
                Risk::Unjudged
            } else {
                Risk::Other
            };
            out.timed.push(Mark { line, time, risk });
            if block.moves == 1 && risk != Risk::Other {
                out.unique.insert(i, risk);
            }
        }
        out.timed.sort_by(|a, b| a.time.total_cmp(&b.time));
        for mark in &out.timed {
            out.bands[mark.risk as usize].push(mark.time);
        }
        out
    }

    pub(crate) fn times(&self, risk: Risk) -> &[f64] {
        &self.bands[risk as usize]
    }

    /// This can differ from the first occurrence when an expanded block
    /// starts with a zero-length move or returns to a previous source line.
    pub(crate) fn timed_start(&self, line: usize) -> Option<f64> {
        self.by_line.get(&line)?.time
    }

    /// Path highlighting requires exactly one motion for that source
    /// block. Expanded cycles have a timeline mark and a line number only.
    pub(crate) fn risk(&self, index: usize) -> Option<Risk> {
        self.unique.get(&index).copied()
    }

    pub(crate) fn on_line(&self, line: usize) -> Option<(&[usize], usize)> {
        let row = self.by_line.get(&line)?;
        Some((&row.findings, row.moves))
    }

    /// Strict on the starting side so playback can resume after a pause.
    pub(crate) fn next(&self, t: f64, reverse: bool, wrap: bool) -> Option<Mark> {
        let marks = &self.timed;
        if reverse {
            let n = marks.partition_point(|m| m.time < t);
            marks.get(..n)?.last().or_else(|| if wrap { marks.last() } else { None }).copied()
        } else {
            let n = marks.partition_point(|m| m.time <= t);
            marks.get(n).or_else(|| if wrap { marks.first() } else { None }).copied()
        }
    }

    /// Catch even a short rapid crossed completely between video frames.
    /// For a looping clock the first event crossed wins, even over several laps.
    pub(crate) fn crossed(&self, start: f64, delta: f64, total: f64, reverse: bool, repeat: bool) -> Option<Mark> {
        if !self.pause || !(total > 0. && total.is_finite() && (0.0..=total).contains(&start) && delta.is_finite() && delta > 0.) {
            return None;
        }
        let mark = self.next(start, reverse, repeat)?;
        let direct = if reverse { start - mark.time } else { mark.time - start };
        let crosses = if direct > 0. {
            if reverse { start - delta <= mark.time } else { start + delta >= mark.time }
        } else {
            let to_edge = if reverse { start } else { total - start };
            let beyond = if reverse { total - mark.time } else { mark.time };
            repeat && delta >= to_edge && delta - to_edge >= beyond
        };
        crosses.then_some(mark)
    }
}

#[cfg(test)]
mod tests;
