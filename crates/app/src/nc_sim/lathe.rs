//! Revolved external NC stock (#2226). Provenance: LinuxCNC Lathe User Information §§3, 7.1 and CamCraft's G40 posts and field simulator.

use camcraft_gcode::SpindleDir;
use flecs_ecs::prelude::World;

use crate::cl::{ArcPlane, Move, MoveKind};
use crate::geometry::Point3;
use crate::stock_sim::preview::{pack_cut_patch, pack_field, CutPatch, FieldLattice};
use crate::stock_sim::{LatheAxis, LathePlan, LatheProfile, Planned, SimOp, Stock, LATHE_HELIX_REFUSAL, LATHE_THREAD_REFUSAL};
use crate::stock_view::{build_stock, display_inputs_of, DEFAULT_TEXELS};
use crate::tools::ToolKind;

use super::{first_line, section_summaries, target_of, tools, NcFinding, NcFindingKind, NcSimError, NcSimOptions, NcSimReport, NcStockSummary, Section};
use NcSimError::Refused;

/// Turning uses the insert footprint. Only a drill feeding along the
/// spindle uses the ordinary drill atom, which points down world Z.
pub(super) fn section_plan(s: &Section<'_>) -> Result<Option<LathePlan>, NcSimError> {
    let t = s.tool;
    let line = first_line(s.src);
    if let Some(offset) = s.src.tool_offset
        && offset != t.number
    {
        return Err(Refused(format!("line {line}: T{:02}{offset:02} selects a separate offset. The tool map holds one offset per station", t.number)));
    }
    if s.src.spindle_dir != SpindleDir::Off && s.src.spindle_rpm.is_none()
        && let Some((_, line)) = s.moves.iter().zip(&s.src.move_lines).find(|(m, _)| m.kind != MoveKind::Rapid)
    {
        return Err(Refused(format!("line {line}: the lathe spindle has no programmed speed S")));
    }

    let [x, y, z] = s.frame.origin;
    let drill = t.tool.kind == ToolKind::Drill;
    if drill && s.frame.sign[2] < 0.0 {
        return Err(Refused(format!("line {line}: axial lathe drilling requires a positive spindle Z axis")));
    }
    for (m, &line) in s.src.toolpath.moves.iter().zip(&s.src.move_lines) {
        if m.arc.is_some_and(|a| a.plane != ArcPlane::Xz) {
            let why = if t.tool.kind == ToolKind::Thread { LATHE_THREAD_REFUSAL } else { LATHE_HELIX_REFUSAL };
            return Err(Refused(format!("line {line}: {why}")));
        }
        if m.from.y != 0.0 || m.to.y != 0.0 {
            return Err(Refused(format!("line {line}: a 2-axis lathe move must stay in the XZ plane")));
        }
        if drill && m.kind != MoveKind::Rapid && (m.arc.is_some() || m.from.x != 0.0 || m.to.x != 0.0) {
            return Err(Refused(format!("line {line}: T{} '{}' must drill axially on the spindle axis", t.number, t.name)));
        }
    }
    if drill {
        return Ok(None);
    }
    let profile = crate::stock_sim::lathe::profile_of(&t.tool)
        .ok_or_else(|| Refused(format!("line {line}: T{} '{}' has no lathe footprint", t.number, t.name)))?;
    let axis = LatheAxis::new(Point3::new(x, y, z), [0.0, 0.0, s.frame.sign[2]])
        .map_err(|e| Refused(format!("line {line}: {e}")))?;
    Ok(Some(LathePlan { profile, axis }))
}

/// The posted path drives the touched-off tip. Shift the working frame
/// for the field only, so endpoints and XZ arc centres share the same
/// inverse translation and the machine still checks the control point.
pub(super) fn centre_moves(s: &Section<'_>) -> Result<Vec<Move>, NcSimError> {
    let (dr, dz) = tools::control_offset(s.tool)
        .map_err(|e| Refused(format!("line {}: {e}", first_line(s.src))))?;
    let mut frame = s.frame;
    frame.origin[0] -= frame.sign[0] * dr;
    frame.origin[2] -= frame.sign[2] * dz;
    s.src.toolpath.moves.iter().zip(&s.src.move_lines).map(|(m, line)| {
        frame.move_to_world(m).map_err(|e| Refused(format!("line {line}: {e}")))
    }).collect()
}

fn cut(stock: &mut Stock, moves: &[Move], p: &Planned, s: &Section<'_>) -> Result<(), NcSimError> {
    let result = if let Some(plan) = p.lathe {
        stock.simulate_lathe_profile(moves, &plan.profile, &plan.axis)
    } else if s.tool.tool.kind == ToolKind::Drill {
        let op = SimOp { moves, radius: p.radius, ball: p.ball, cone: p.cone, corner: p.corner };
        if p.drill { stock.simulate_drill(&[op]) } else { stock.simulate(&[op]) }
    } else {
        return Err(Refused(format!("{}: missing lathe plan for turning section", p.name)));
    };
    result.map_err(|e| Refused(format!("{}: {e}", p.name)))
}

enum Contact {
    Cut,
    Near,
    Clear,
}

/// Compare signs at the field's cell centres, including cells below a
/// standing surface. The stock is max(mesh, cut). Only the dirty bricks
/// can change. Use the raw packed layers, without display smoothing.
fn contact(before: &FieldLattice, patch: &CutPatch) -> Result<Contact, NcSimError> {
    let mut result = Contact::Clear;
    for (start, values) in patch.chunks() {
        let end = start.saturating_add(values.len());
        let (Some(mesh), Some(cut)) = (before.mesh.get(start..end), before.cut.get(start..end)) else {
            return Err(Refused("lathe contact samples fall outside the stock field".into()));
        };
        for ((&surface, &old), &new) in mesh.iter().zip(cut).zip(values) {
            let material = surface.max(old);
            if material < 0.0 && new > material {
                if new >= 0.0 {
                    return Ok(Contact::Cut);
                }
                if f64::from(new) > -before.meta.cell {
                    result = Contact::Near;
                }
            }
        }
    }
    Ok(result)
}

fn patch_of(stock: &mut Stock, before: &FieldLattice) -> Result<CutPatch, NcSimError> {
    let Stock::Field(f) = stock else { return Err(Refused("lathe contact needs a stock field".into())) };
    let dirty = f.take_dirty_bricks();
    Ok(pack_cut_patch(f, &before.meta, &dirty))
}

/// Probe each rapid on a fresh clone of the uncut field. Its sweep can
/// change max(mesh, old_cut) only where it exceeds both. Compare with
/// the live layers in `before`, without copying all prior cut bricks.
/// Group ordinary running cuts between probes into one batch.
fn judge(
    stock: &mut Stock,
    blank: &Stock,
    before: &mut FieldLattice,
    p: &Planned,
    s: &Section<'_>,
    findings: &mut Vec<NcFinding>,
) -> Result<(), NcSimError> {
    let stopped = s.src.spindle_dir == SpindleDir::Off;
    let mut at = 0;
    while let Some(&mv) = p.moves.get(at) {
        let Some(&line) = s.src.move_lines.get(at) else {
            return Err(Refused(format!("{}: missing source line for lathe move", p.name)));
        };
        let rapid = mv.kind == MoveKind::Rapid;
        let patch = if rapid {
            let mut probe = blank.clone();
            cut(&mut probe, &[Move { kind: MoveKind::Feed, ..mv }], p, s)?;
            patch_of(&mut probe, before)?
        } else {
            let first = at;
            if !stopped {
                while p.moves.get(at + 1).is_some_and(|m| m.kind != MoveKind::Rapid) {
                    at += 1;
                }
            }
            cut(stock, &p.moves[first..=at], p, s)?;
            patch_of(stock, before)?
        };
        at += 1;
        if !patch.fits(before.cut.len()) {
            return Err(Refused(format!("line {line}: invalid stock field update")));
        }
        if rapid || stopped {
            let hit = match (rapid, contact(before, &patch)?) {
                (_, Contact::Clear) => None,
                (true, Contact::Cut) => Some((NcFindingKind::RapidInStock, "the rapid enters remaining stock")),
                (true, Contact::Near) => Some((NcFindingKind::RapidNotJudged, "the rapid is within one field cell of material")),
                (false, Contact::Cut) => Some((NcFindingKind::SpindleStopped, "the spindle is stopped while the tool cuts stock")),
                (false, Contact::Near) => Some((NcFindingKind::Path, "the spindle is stopped and the field cannot resolve a thin cut or a touch")),
            };
            if let Some((kind, message)) = hit
                && !findings.iter().rev().take_while(|f| (f.section, f.line) == (s.src.index, line)).any(|f| f.kind == kind)
            {
                findings.push(NcFinding { line, section: s.src.index, kind, message: format!("line {line}: {message}") });
            }
        }
        if !rapid {
            patch.apply(&mut before.cut).map_err(Refused)?;
        }
    }
    Ok(())
}

fn summary(stock: &Stock) -> Result<NcStockSummary, NcSimError> {
    let cols = stock.columns().map_err(|e| Refused(e.to_string()))?;
    let (nx, ny) = (cols.nx(), cols.ny());
    let mut max_top = f64::NEG_INFINITY;
    for iy in 0..ny {
        for ix in 0..nx {
            max_top = max_top.max(cols.top_at(ix, iy));
        }
    }
    Ok(NcStockSummary {
        cells_x: nx, cells_y: ny, cell_mm: cols.cell(),
        max_top_z_mm: max_top.is_finite().then_some(max_top),
    })
}

pub(super) fn simulate(
    world: &World,
    opts: &NcSimOptions,
    sections: &[Section<'_>],
    planned: Vec<Planned>,
    tol: f64,
) -> Result<NcSimReport, NcSimError> {
    // Same field, stock placement and cell as PlaySeed::of_planned.
    // build_stock uses Stock::from_facets with FIELD_BAND after subdivision.
    let (facets, planned, cell) = display_inputs_of(world, DEFAULT_TEXELS, planned, opts.setup.clone()).map_err(Refused)?;
    let blank = build_stock(&facets, cell).map_err(Refused)?;
    let mut stock = blank.clone();
    let mut before = stock.field().and_then(pack_field)
        .ok_or_else(|| Refused("the lathe stock field exceeds the contact sampling budget".into()))?;
    if !before.mesh.iter().any(|&sample| sample < 0.0) {
        return Err(Refused(format!("the {cell:.6} mm field cannot resolve the interior of the lathe stock")));
    }
    let mut findings = Vec::new();
    for (p, s) in planned.iter().zip(sections) {
        judge(&mut stock, &blank, &mut before, p, s, &mut findings)?;
    }
    let mut notes = vec![
        format!("Lathe cuts and rapids use sampled tool footprints at {cell:.6} mm. Holder and fixture contact are not judged."),
        "Contact on features thinner than a field cell can be missed.".into(),
        "Deviation reads top Z only. It cannot rule out gouges on side walls, inside bores or under shoulders.".into(),
    ];
    if planned.iter().any(|p| p.lathe.is_some_and(|l| matches!(l.profile, LatheProfile::Thread { .. }))) {
        notes.push("Thread passes show the revolved insert envelope. Helical crests and roots are not judged.".into());
    }
    if sections.iter().any(|s| s.src.css_m_min.is_some()) {
        notes.push("G96 spindle checks use the RPM clamp. Feed per revolution uses peak RPM on lines and the clamp on arcs.".into());
    }
    let target = target_of(world, opts);
    let deviation = if target.is_empty() {
        notes.push("no target model - the deviation is not judged".into());
        None
    } else {
        Some(stock.deviate(&target, tol).map_err(|e| Refused(e.to_string()))?)
    };
    let fixtures = opts.fixtures.clone().unwrap_or_else(|| crate::fixture::boxes_for(world, opts.setup.as_deref()));
    let mut program_problems = Vec::new();
    if !fixtures.is_empty() {
        program_problems.push("The setup contains fixtures. Lathe fixture clearance is unverified.".into());
    }
    Ok(NcSimReport {
        sections: section_summaries(sections), stock: summary(&stock)?, deviation, tol, findings, program_problems, notes,
    })
}
