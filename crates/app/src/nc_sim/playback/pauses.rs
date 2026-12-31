//! Source-aware pauses (#2221). Provenance: CamCraft's DwellEvent::after_move,
//! Script::cum and Seg::dwell contracts. Cycle dwells already live on moves.
use std::collections::BTreeMap;

use super::{ParsedProgram, Section, sim};

/// A stationary interval on the playback clock, in seconds, end excluded.
#[derive(Clone, Copy, Debug)]
pub struct Pause {
    pub line: usize,
    pub start: f64,
    pub end: f64,
}

/// Stretch the window of the move the reader recorded. Inserting a
/// zero-distance move instead would put the worker one cut ahead. Match
/// by section and local move number, since loops can repeat a line.
pub(super) fn attach(
    script: &mut sim::Script,
    source: &[usize],
    sections: &[Section<'_>],
    program: &ParsedProgram,
    notes: &mut Vec<String>,
) -> Result<Vec<Pause>, String> {
    if !program.stops.is_empty() {
        notes.push(format!("Playback skips {} program or optional stops. Their duration is unknown.", program.stops.len()));
    }
    let mut pending = BTreeMap::new();
    let mut skipped = 0;
    for event in &program.dwells {
        if event.seconds == 0.0 {
            continue;
        }
        if let Some(i) = event.after_move {
            pending.entry((event.section, i)).or_insert_with(Vec::new).push(event);
        } else {
            skipped += 1;
        }
    }
    let mut pauses = Vec::new();
    if !pending.is_empty() {
        let mut extra = 0.0;
        let mut previous = None;
        let mut local = 0;
        for (i, (seg, end)) in script.segs.iter_mut().zip(&mut script.cum).enumerate() {
            *end += extra;
            if script.connectors.binary_search(&i).is_ok() {
                continue;
            }
            if previous != Some(seg.op) {
                local = 0;
                previous = Some(seg.op);
            }
            let key = (sections[source[seg.op]].src.index, local);
            local += 1;
            // A pilot pass repeats the moves but not the machine's G4.
            let Some(events) = pending.remove(&key) else { continue };
            for event in events {
                let start = *end;
                extra += event.seconds;
                seg.dwell += event.seconds;
                *end += event.seconds;
                pauses.push(Pause { line: event.line, start, end: *end });
            }
        }
        script.total = script.cum.last().copied().unwrap_or(0.0);
        if !script.total.is_finite() {
            return Err("NC dwell exceeds the playback time limit".into());
        }
        skipped += pending.values().map(Vec::len).sum::<usize>();
    }
    if skipped > 0 {
        notes.push(format!("Playback skips {skipped} dwells without a preceding simulated move in their section."));
    }
    Ok(pauses)
}
