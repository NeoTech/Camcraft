//! The tools of a run as the window lists them (#9456), with no UI: each
//! tool that the caller or the job stated, as the checks read it, and the
//! lines of the program that use it. The window names them; no check reads
//! them from here.
//! Provenance: our own model over the T map of `check` and the sim job.

use camcraft_sim::HolderBand;

use crate::check::args::{Args, ToolSpec};
use crate::check::{Inputs, gauge};

/// The end of a cutter, as the stock is cut with it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum End {
    /// A flat end. A tool that states no other end is cut as this.
    Flat,
    Ball,
    /// A bull nose, with its corner radius in mm.
    Bull(f64),
    /// A drill, with its point angle in degrees.
    Drill(f64),
}

/// What a part of the stack of a tool is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Cutter,
    Shank,
    Holder,
}

/// One part of the stack of a tool: a cylinder about the axis of the tool.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Band {
    pub part: Part,
    /// The height of its lower end and of its upper end over the tip, in mm.
    pub from: f64,
    pub to: f64,
    /// Its diameter in mm. The end of the cutter is narrower ([`ToolRow::end`]).
    pub diameter: f64,
}

/// One tool of the run.
#[derive(Clone, Debug, PartialEq)]
pub struct ToolRow {
    /// The T number.
    pub number: u32,
    /// The diameter of the cutter in mm.
    pub diameter: f64,
    pub end: End,
    /// Whether the end is stated; a tool that states none is cut as a flat end.
    pub end_stated: bool,
    /// A touch probe: it measures, and it cuts nothing.
    pub probe: bool,
    /// The length of the flutes in mm, where it is stated.
    pub flute: Option<f64>,
    /// The shank between the flutes and the holder: its diameter and its length in mm.
    pub shank: Option<(f64, f64)>,
    /// The holder: its largest diameter and its length in mm.
    pub holder: Option<(f64, f64)>,
    /// The whole length from the tip to the gauge line in mm (#9060), where
    /// the flutes and the holder are stated.
    pub length: Option<f64>,
    /// Whether the tool has an edge at its centre (#7967); `None`: not stated.
    pub center_cut: Option<bool>,
    /// The stack from the tip up, where the length of the flutes is stated:
    /// without it, no part has a known height over the tip.
    pub stack: Vec<Band>,
    /// The first and the last NC line of the moves with this tool; `None`
    /// for a tool that no move of the program uses.
    pub lines: Option<(usize, usize)>,
    /// How many moves the program makes with this tool.
    pub moves: usize,
}

/// The end that `tool` is cut with.
fn end(tool: &ToolSpec) -> End {
    if tool.ball {
        return End::Ball;
    }
    tool.point.map(End::Drill).or(tool.corner.map(End::Bull)).unwrap_or(End::Flat)
}

/// The stack of `tool` from the tip up. `segments` are the holder segments
/// of a job, which the holder law reads; a T map has one holder cylinder.
fn stack(tool: &ToolSpec, segments: Option<&[HolderBand]>) -> Vec<Band> {
    let Some(flute) = tool.flute else { return Vec::new() };
    let mut out = vec![Band { part: Part::Cutter, from: 0.0, to: flute, diameter: tool.diameter }];
    let mut top = flute;
    if let Some((diameter, length)) = tool.shank {
        out.push(Band { part: Part::Shank, from: top, to: top + length, diameter });
        top += length;
    }
    match (segments, tool.holder) {
        (Some(segments), _) => {
            out.extend(segments.iter().map(|s| Band { part: Part::Holder, from: s.above, to: s.above + s.len, diameter: 2.0 * s.r }));
        }
        (None, Some((diameter, length))) => out.push(Band { part: Part::Holder, from: top, to: top + length, diameter }),
        (None, None) => {}
    }
    out
}

/// The tools of the run of `a`, by T number: those of the job, else those
/// of the T map.
pub(super) fn rows(a: &Args, inputs: &Inputs) -> Vec<ToolRow> {
    let job = inputs.job.as_deref();
    let tools = job.map_or(&a.tools, |j| &j.tools);
    tools
        .iter()
        .map(|(n, tool)| {
            let n = *n;
            let used = || inputs.program.sections.iter().filter(move |s| s.tool == Some(n));
            let first = used().flat_map(|s| s.lines.iter().copied()).min();
            let last = used().flat_map(|s| s.lines.iter().copied()).max();
            ToolRow {
                number: n,
                diameter: tool.diameter,
                end: end(tool),
                // A job states the corner radius of each tool, so a flat end also.
                end_stated: job.is_some() || tool.end_stated(),
                probe: tool.probe,
                flute: tool.flute,
                shank: tool.shank,
                holder: tool.holder,
                length: gauge::length(Some(n), tools),
                center_cut: tool.center_cut,
                stack: stack(tool, job.and_then(|j| j.holder_segments(n))),
                lines: first.zip(last),
                moves: used().map(|s| s.moves.len()).sum(),
            }
        })
        .collect()
}
