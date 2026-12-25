//! The stock check of `camcraft-sim check` (#2586): the program cuts a
//! stock box move by move, and before each move is cut it is judged
//! against the material that is left: a rapid through material, and the holder law (the
//! shank and holder bands over the flute must not meet material). A drill is cut with its
//! point cone, and a rapid that goes straight up reads it with that cone too (`cutter`). A
//! section cut at an A index (#5120) is cut and judged in the part frame, with the disc and
//! the bands square to its tool axis (`posed`).
//! Provenance: height-field and distance-field stock removal is general
//! CAM verification practice from published literature (the `stock_sim`
//! module states its sources); the band stack over the flute is the
//! holder law of the `verify` module. The move-by-move order is ours.

use std::collections::BTreeMap;

use camcraft_gcode::SpindleDir;
use camcraft_sim::cl::{Move, MoveKind};
use camcraft_sim::geometry::Point3;
use camcraft_sim::stock_sim::{auto_cell, Stock, FIELD_BAND};

use super::args::ToolSpec;
use super::cutter::{bands, cut, straight_up, Cutter};
use super::{entry::Entry, entry_feed::Feed};
use super::frames::{shifted, span};
use super::job::{round_stock, Shapes};
use super::posed::{ring_disc, Column};
use super::probe::{Probe, ProbeMode};
use super::program::Program;
use super::report::{Frame, Position, Report};
use super::stopped::Cut;

const CHECK: &str = "stock";
const HOLDER: &str = "holder law";
const SPINDLE: &str = "spindle";

/// The spindle check did not run for `why`.
fn spindle_gap(report: &mut Report, why: &str) {
    report.not_judged(SPINDLE, &format!("{why}: the spindle state is not judged"));
}
/// The most sample points along one move.
const MAX_SAMPLES: usize = 20_000;

/// The sample points of the tool tip along `mv`, about `step` apart,
/// the two ends exact. `false`: the limit is reached, and the points
/// stop before the end of the move or are more than `step` apart.
pub fn samples(mv: &Move, step: f64) -> (Vec<Point3>, bool) {
    let mut out = vec![mv.from];
    let mut whole = true;
    let mut segments = mv.segments3(step * 0.25).into_iter().peekable();
    while let Some((a, b)) = segments.next() {
        let len = ((b.x - a.x).powi(2) + (b.y - a.y).powi(2) + (b.z - a.z).powi(2)).sqrt();
        let need = (len / step).ceil();
        whole &= need <= MAX_SAMPLES as f64;
        let n = need.clamp(1.0, MAX_SAMPLES as f64) as usize;
        for k in 1..=n {
            let f = k as f64 / n as f64;
            out.push(Point3::new(a.x + (b.x - a.x) * f, a.y + (b.y - a.y) * f, a.z + (b.z - a.z) * f));
        }
        if out.len() > MAX_SAMPLES && segments.peek().is_some() {
            return (out, false);
        }
    }
    (out, whole)
}

/// Whether the disc of radius `r` about `(x, y)` at height `z` holds
/// material deeper than `thr`: the ring disc in the X-Y plane.
pub(super) fn disc_in_material(stock: &Stock, p: Point3, r: f64, thr: f64, reads: &mut usize) -> Result<bool, ()> {
    ring_disc(stock, p, ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0]), r, thr, reads)
}

/// Judge and cut each section in order. `tools` is the T map; `shapes` is what a sim job
/// states beyond it (#2588): a round stock, bull corners and holder segments.
pub fn check(
    program: &Program, stock_box: [f64; 6], tools: &BTreeMap<u32, ToolSpec>, cell: Option<f64>, shapes: &Shapes,
    report: &mut Report,
) {
    let [x0, y0, z0, x1, y1, z1] = stock_box;
    let r_min = tools.values().map(|t| 0.5 * t.diameter).fold(f64::INFINITY, f64::min);
    let cell = cell.unwrap_or_else(|| auto_cell(r_min, x1 - x0, y1 - y0));
    // A finite slab must have room for a probe to read the required
    // penetration past both Z faces. Otherwise the grid can hide it.
    if z1 - z0 <= 2.0 * cell.max(0.01) {
        let why = "the stock thickness is too small for the disc probe resolution (--cell)";
        report.not_judged(CHECK, why);
        return spindle_gap(report, why);
    }
    let built = if shapes.round {
        round_stock(stock_box, cell)
    } else {
        Stock::field_box(Point3::new(x0, y0, z0), Point3::new(x1, y1, z1), cell, FIELD_BAND)
    };
    let mut stock = match built {
        Ok(s) => s,
        Err(e) => {
            let why = format!("the stock box does not build: {e}");
            report.not_judged(CHECK, &why);
            return spindle_gap(report, &why);
        }
    };
    let base = program.sections.first().map(|s| (s.offset, s.origin));
    let (mut judged, mut rapids, mut found, mut holder_found, mut spindle_found) = (0usize, 0usize, 0usize, 0usize, 0usize);
    let mut spindle_open = false;
    // The NC line of the last move that the stopped-spindle probe could not decide.
    let mut spindle_near: Option<usize> = None;
    // The NC line of the last rapid, and of the last holder-law move, that was sampled in part.
    let (mut stock_part, mut holder_part): (Option<usize>, Option<usize>) = (None, None);
    let mut holder_unstated: Vec<u32> = Vec::new();
    // Whether a move with a tool axis (#5120) has been cut: then material can stand past air
    // on any column, and each probe reads its whole column.
    let mut posed_cut = false;
    let mut entry = Entry::default();
    // The line of the last rapid, holder and spindle finding.
    let mut named: [Option<usize>; 3] = [None; 3];
    for s in &program.sections {
        // #7967: also the moves that this check skips, and the sections that it leaves out.
        s.lines.iter().zip(&s.blind).filter(|(_, blind)| **blind).for_each(|(line, _)| entry.blind(*line));
        let Some((first, last)) = span(&s.lines, &s.skip) else {
            if !s.moves.is_empty() {
                entry.unread();
            }
            continue;
        };
        entry.arrive((first, last));
        let Some(shift) = base.and_then(|b| super::frames::shift(b, (s.offset, s.origin))) else {
            let why = format!("lines {first}-{last} (G{}): the machine positions of this work offset and the stock's are not both given (--wcs)", 53 + s.offset);
            report.not_judged(CHECK, &why);
            spindle_open = true;
            spindle_gap(report, &why);
            continue;
        };
        // #5120: the part turns about its own offset's Y0 Z0, and the stock is in the
        // first section's frame: the two agree only when the frames differ along X alone.
        if let Some(a) = s.first_on_part()
            && (shift[1] != 0.0 || shift[2] != 0.0)
        {
            let why = format!("lines {first}-{last} (G{}): cut at A{a} about this work offset's Y0 Z0, and the stock's offset has another Y or Z origin", 53 + s.offset);
            report.not_judged(CHECK, &why);
            spindle_open = true;
            spindle_gap(report, &why);
            continue;
        }
        let tool = match s.tool.map(|n| (n, tools.get(&n))) {
            Some((_, Some(t))) => *t,
            Some((n, None)) => {
                let why = format!("lines {first}-{last}: T{n} is not in --tools");
                report.not_judged(CHECK, &why);
                spindle_open = true;
                spindle_gap(report, &why);
                continue;
            }
            None => {
                let why = format!("lines {first}-{last}: no tool is loaded (no T word before them)");
                report.not_judged(CHECK, &why);
                spindle_open = true;
                spindle_gap(report, &why);
                continue;
            }
        };
        let watch = s.spindle_dir == SpindleDir::Off && !tool.probe;
        let t_no = s.tool.unwrap_or_default();
        let r = 0.5 * tool.diameter;
        let shape = Cutter { r, ball: tool.ball, corner: shapes.corner.get(&t_no).copied(), point: shapes.point.get(&t_no).copied() };
        // The segments of a job's holder stand in place of the one holder band.
        let stack = bands(&tool).map(|mut stack| {
            if let Some(segments) = shapes.holder.get(&t_no) {
                stack.retain(|b| b.0 != "holder");
                stack.extend(segments.iter().map(|b| ("holder", b.r, b.above)));
            }
            stack
        });
        if stack.is_none() && !holder_unstated.contains(&t_no) {
            holder_unstated.push(t_no);
        }
        let mut pending: Vec<Move> = Vec::new();
        entry.section(t_no, &tool, s.offset, s.origin, s.index_a);
        for (k, (((mv, line), skip), blind)) in s.moves.iter().zip(&s.lines).zip(&s.skip).zip(&s.blind).enumerate() {
            if *skip {
                entry.unread();
                continue;
            }
            let mv = shifted(mv, shift);
            let (on_part, turns) = (s.on_part(k), s.turns(k));
            let frame = on_part.map(|a| format!(" (part frame, A{a})")).unwrap_or_default();
            let in_frame = on_part.map_or(Frame::Stock, |a| Frame::Part { a });
            // A line that turns A is many short moves (#2224): each finding names it one time.
            let first_of = |last: &mut Option<usize>| last.replace(*line) != Some(*line) || !turns;
            let (pts, whole) = samples(&mv, cell);
            // The upright probe for an upright move on a stock that only upright moves cut.
            let column = match (mv.axis, posed_cut) {
                (None, false) => None,
                (axis, _) => match Column::new(axis.unwrap_or([0.0, 0.0, 1.0]), stock_box) {
                    Some(c) => Some(c),
                    None => {
                        let why = format!("line {line}: the tool axis is not a direction; later moves are not judged");
                        report.not_judged(CHECK, &why);
                        spindle_gap(report, &why);
                        return;
                    }
                },
            };
            let mode = match (mv.kind == MoveKind::Rapid, watch) {
                (true, _) => ProbeMode::Rapid { point: shape.point.filter(|_| straight_up(&mv)) },
                (false, true) => ProbeMode::WatchedFeed {
                    core: if tool.ball || shape.point.is_some() { 0.0 } else { r - shape.corner.unwrap_or(0.0) },
                },
                (false, false) => ProbeMode::Other,
            };
            let probe = |st: &Stock| Probe::run(st, &pts, mode, r, stack.as_deref(), [z0, z1], column);
            let mut hit = probe(&stock);
            // Material only goes: a probe that is clean on the stock
            // before the pending moves is clean after them. A suspected
            // hit is read again on the exact stock.
            if hit.any() && !pending.is_empty() {
                if let Err(e) = cut(&mut stock, &mut pending, shape) {
                    let why = format!("line {line}: the stock engine refuses a move: {e}; later moves are not judged");
                    report.not_judged(CHECK, &why);
                    return spindle_gap(report, &why);
                }
                hit = probe(&stock);
            }
            // #7967: the entry check reads the move on the stock before it is cut (`entry_feed`).
            let posed = on_part.is_some() || posed_cut;
            let feed = Feed { mv: &mv, pts: (&pts, whole), line: *line, blind: *blind, posed, turns, t_no, tool: &tool, shape, z: [z0, z1], cell };
            if let Err(e) = entry.visit(&feed, &mut stock, &mut pending, report) {
                return report.not_judged(CHECK, &format!("line {line}: the stock engine refuses a move: {e}; later moves are not judged"));
            }
            if mv.kind == MoveKind::Rapid {
                rapids += 1;
            }
            if let Some(p) = hit.rapid && first_of(&mut named[0]) {
                found += 1;
                let what = format!("line {line}: the rapid runs T{t_no} through material at X{:.3} Y{:.3} Z{:.3}{frame}", p.x, p.y, p.z);
                report.fail_at(CHECK, &what, Position { x: p.x, y: p.y, z: p.z, frame: in_frame });
            }
            if let Some((name, p)) = hit.band && first_of(&mut named[1]) {
                holder_found += 1;
                let what = format!("line {line}: the {name} of T{t_no} meets material at X{:.3} Y{:.3} Z{:.3} (tip){frame}", p.x, p.y, p.z);
                report.fail_at(HOLDER, &what, Position { x: p.x, y: p.y, z: p.z, frame: in_frame });
            }
            match hit.cut {
                Cut::Clear => {}
                Cut::Hit(_) if !first_of(&mut named[2]) => {}
                Cut::Hit(p) => {
                    spindle_found += 1;
                    let what = format!("line {line}: the spindle is stopped while T{t_no} cuts stock at X{:.3} Y{:.3} Z{:.3}{frame}", p.x, p.y, p.z);
                    report.fail_at(SPINDLE, &what, Position { x: p.x, y: p.y, z: p.z, frame: in_frame });
                }
                // Below the field's resolution a thin cut and a touch read the same: never a pass.
                Cut::Unsure(p) => {
                    spindle_open = true;
                    if spindle_near != Some(*line) {
                        let why = format!(
                            "line {line}: the spindle is stopped and T{t_no} runs within the stock resolution (cell {cell:.4} mm) of material at X{:.3} Y{:.3} Z{:.3}{frame}: a thin cut or a touch, this move is not judged",
                            p.x, p.y, p.z
                        );
                        report.not_judged(SPINDLE, &why);
                    }
                    spindle_near = Some(*line);
                }
            }
            if hit.exhausted {
                let why = format!("line {line}: the disc probe exceeds its work limit; this and later moves are not judged");
                report.not_judged(CHECK, &why);
                report.not_judged(HOLDER, &why);
                return spindle_gap(report, &why);
            }
            // The findings above stand; the points that were not read prove nothing (#8015).
            if !whole {
                let why = format!("line {line}: the move needs more than {MAX_SAMPLES} sample points at cell {cell:.4} mm and is read in part only: this move is not judged");
                let watched = matches!(mode, ProbeMode::WatchedFeed { .. });
                spindle_open |= watched;
                for (uses, check, last) in [
                    (mv.kind == MoveKind::Rapid, CHECK, &mut stock_part),
                    (stack.is_some(), HOLDER, &mut holder_part),
                    (watched, SPINDLE, &mut spindle_near),
                ] {
                    if uses && last.replace(*line) != Some(*line) {
                        report.not_judged(check, &why);
                    }
                }
            }
            posed_cut |= on_part.is_some();
            pending.push(mv);
            judged += 1;
        }
        if let Err(e) = cut(&mut stock, &mut pending, shape) {
            let why = format!("lines {first}-{last}: the stock engine refuses a move: {e}; later moves are not judged");
            report.not_judged(CHECK, &why);
            return spindle_gap(report, &why);
        }
    }
    if judged == 0 {
        let why = "no move of the program was judged";
        report.not_judged(CHECK, why);
        if !spindle_open {
            spindle_gap(report, why);
        }
        return;
    }
    if found == 0 && stock_part.is_none() {
        report.pass(CHECK, &format!("{judged} moves cut, {rapids} rapids clear of material (cell {cell:.4} mm)"));
    }
    if spindle_found == 0 && !spindle_open {
        report.pass(SPINDLE, "no feed, arc or cycle cuts stock with the spindle stopped");
    }
    for t in &holder_unstated {
        let why = shapes.unstated.get(t).map_or("the T map states no flute length and holder (flute=, holder=)", String::as_str);
        report.not_judged(HOLDER, &format!("T{t}: {why}"));
    }
    if holder_found == 0 && judged > 0 && holder_unstated.is_empty() && holder_part.is_none() {
        report.pass(HOLDER, "no shank or holder band meets material");
    }
    entry.close(cell, report);
}
