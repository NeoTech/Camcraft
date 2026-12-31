//! The NC runner's read-only window inputs (#2221). Provenance: CamCraft's
//! own #2218 plan, work frames, #4990 pilot split and script connector law.
mod inputs;
mod pauses;
pub use camcraft_gcode::ParsedProgram;
pub use inputs::{Inputs, MAX_BYTES, controls, parse, suggested};
pub use pauses::Pause;

use flecs_ecs::prelude::World;
use std::collections::HashSet;

use super::{NcSimError, NcSimOptions, NcSimReport, NcToolMap, Prepared, Section};
use crate::{posting, sim, stock_play::PlaySeed, stock_sim::Planned};

/// A move always carries its original block, even when one cycle made
/// several moves. A connector added by the transport has no source line.
#[derive(Debug)]
pub struct Playback {
    pub seed: PlaySeed,
    pub script: sim::Script,
    pub lines: Vec<Option<usize>>,
    /// Standalone dwell blocks have time and a source line but no move.
    pub pauses: Vec<Pause>,
    pub report: NcSimReport,
    pub tools: NcToolMap,
    /// World paths before the pilot split, for the native path overlay.
    pub paths: Vec<crate::cl::Toolpath>,
    /// Source path of each script operation. A stepped counterbore's
    /// face and pilot share a path without shifting later sections.
    pub path_indices: Vec<usize>,
    /// One entry per script operation, including a second display pass
    /// for the pilot of a stepped counterbore.
    pub stations: Vec<u32>,
    pub frames: Vec<super::NcFrame>,
    /// World translation from the programmed point to the cutter datum
    /// carried by the stock plan (the nose centre for a turning body).
    pub cutter_shifts: Vec<[f64; 3]>,
}

struct Passes {
    planned: Vec<Planned>,
    /// Index into the prepared (not raw) sections. A toolless rapid is
    /// a finding but has no cutter in the field.
    source: Vec<usize>,
}

fn passes(plans: Vec<Planned>, sections: &[Section<'_>]) -> Passes {
    let mut source = Vec::with_capacity(plans.len());
    let mut planned = Vec::with_capacity(plans.len());
    let mut names = HashSet::new();
    for (i, (mut p, s)) in plans.into_iter().zip(sections).enumerate() {
        // PlayIndex looks up a pass by name. A repeated subprogram and
        // its pilot must never seek into the first pass of that name.
        if !names.insert(p.name.clone()) {
            p.name.push_str(&format!(" · section {}", i + 1));
        }
        let pilot =
            camcraft_tools::hole_kinds::pilot(&s.tool.tool).map(|(pr, len)| crate::stock_sim::pilot_pass(&mut p, pr, len));
        planned.push(p);
        source.push(i);
        if let Some(mut pilot) = pilot {
            pilot.name.push_str(" · pilot");
            planned.push(pilot);
            source.push(i);
        }
    }
    Passes { planned, source }
}

fn field(world: &World, opts: &NcSimOptions, planned: Vec<Planned>, tol: f64, texels: f64) -> Result<PlaySeed, NcSimError> {
    let target = super::target_of(world, opts);
    let part = (!target.is_empty()).then_some(target);
    PlaySeed::of_planned(world, planned, opts.setup.clone(), part, tol, texels).map_err(NcSimError::Refused)
}

pub(super) fn seed(world: &World, opts: &NcSimOptions, prep: Prepared<'_>, texels: f64) -> Result<PlaySeed, NcSimError> {
    let plan = passes(prep.planned, &prep.sections);
    field(world, opts, plan.planned, prep.tol, texels)
}

/// Build the normal Simulate timeline, stock and line findings for an
/// external file. The script follows the programmed point. The stock
/// follows the cutter plan, which can carry an offset to the nose centre.
///
/// # Errors
/// A refusal from the NC runner, a truncated timeline or a broken line map.
pub fn run(world: &World, program: &ParsedProgram, opts: &NcSimOptions, texels: f64) -> Result<Playback, String> {
    let tools = super::unmapped_tools(world, program, opts).map_err(|e| e.to_string())?;
    let prep = super::prepare(world, program, opts, &tools).map_err(|e| e.to_string())?;
    let plan = passes(prep.planned, &prep.sections);
    let paths: Vec<_> = prep
        .sections
        .iter()
        .map(|s| {
            let mut path = s.src.toolpath.clone();
            path.moves.clone_from(&s.moves);
            // sim::move_dwells matches each drilled bottom to a feed endpoint.
            // A cycle left in work coordinates would pause after the retract.
            for cycle in &mut path.cycles {
                let [x, y, z] = s.frame.origin;
                let [sx, sy, sz] = s.frame.sign;
                cycle.xy.x = x + sx * cycle.xy.x;
                cycle.xy.y = y + sy * cycle.xy.y;
                cycle.r_z = z + sz * cycle.r_z;
                cycle.entry_z = z + sz * cycle.entry_z;
                cycle.bottom_z = z + sz * cycle.bottom_z;
            }
            path
        })
        .collect();
    let mount = (String::new(), prep.machine);
    let traverse = sim::Traverse::from_machine(&posting::machine_value_for(&mount));
    let ops = plan.planned.iter().zip(&plan.source).map(|(p, &i)| (p.name.as_str(), &paths[i]));
    let mut script = sim::script(ops, &traverse);
    if script.truncated || script.is_empty() || script.ops.len() != plan.source.len() {
        return Err("NC playback needs a complete timeline within the simulation limits".into());
    }
    let Passes { planned, source } = plan;
    let stations = source.iter().map(|&i| prep.sections[i].tool.number).collect();
    let frames = source.iter().map(|&i| prep.sections[i].frame).collect();
    // The headless planner alone applies the rigid tip offset (#630).
    // Read back that displacement in the signed work frame. Re-applying
    // an orientation table here would count an axis reversal twice.
    let cutter_shifts = planned
        .iter()
        .zip(&source)
        .map(|(p, &i)| {
            let a = prep.sections[i].moves.first().ok_or("empty NC section")?.from;
            let b = p.moves.first().ok_or("empty NC stock pass")?.from;
            Ok([b.x - a.x, b.y - a.y, b.z - a.z])
        })
        .collect::<Result<Vec<_>, &str>>()?;
    let mut blocks = source.iter().flat_map(|&i| prep.sections[i].src.move_lines.iter().copied());
    let mut lines = Vec::with_capacity(script.segs.len());
    for index in 0..script.segs.len() {
        lines.push(if script.connectors.binary_search(&index).is_ok() {
            None
        } else {
            Some(blocks.next().ok_or("NC playback segment has no source line")?)
        });
    }
    let seed = field(world, opts, planned, prep.tol, texels).map_err(|e| e.to_string())?;
    if blocks.next().is_some() || lines.iter().flatten().count() != seed.index().total() {
        return Err("NC sources, script and stock plan disagree on the move count".into());
    }
    let mut report = super::simulate_nc(world, program, opts).map_err(|e| e.to_string())?;
    opts.describe_edges(&mut report);
    let pauses = pauses::attach(&mut script, &source, &prep.sections, program, &mut report.notes)?;
    if source.len() != prep.sections.len() {
        report.notes.push("The display plays a counterbore in two passes, face and pilot. Its time includes both.".into());
    }
    Ok(Playback { script, lines, pauses, report, seed, tools, paths, path_indices: source, stations, frames, cutter_shifts })
}
