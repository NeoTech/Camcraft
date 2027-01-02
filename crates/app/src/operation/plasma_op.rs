//! The Plasma Profile operation's seed and generation (#670): the op's
//! stored numbers resolved against the world (heights, the torch's
//! kerf), the picked contours or the model's through-silhouette as the
//! geometry, and `plasma::plasma_profile` run over them.
//!
//! Provenance: our own glue over the motion crate's plasma generator,
//! whose module head cites the public sources (Hypertherm's cut
//! direction guidance, the LinuxCNC Plasma Primer §13, Tormach's 1300PL
//! manual and PathPilot post guidelines).

use crate::cl::Toolpath;
use crate::geo2d::{Loop, Point2, Region};
use crate::geometry::Triangle;
use crate::geometry::slice;
use crate::machining2d::GenError;
use crate::plasma::{plasma_profile_with_overrides, PlasmaParams, SMALL_HOLE_DIA, SMALL_HOLE_FEED};
use crate::tools::{Tool, ToolKind};
use crate::verify::Warning;

use super::kinds::Carried;
use super::material::FOOTPRINT_SAMPLES;
use super::types::{OpParams, PlasmaComp, PlasmaOp};
use super::ResolvedHeights;

/// The plasma draft: the carried heights (plate top and bottom), the
/// torch's own kerf, computer compensation, arc leads of 5 mm in and
/// 3 mm out, the Primer's small-hole numbers, no overburn, and every
/// controller number blank (AutoFS decides).
pub(super) fn seed_plasma_profile(c: &Carried) -> OpParams {
    OpParams::PlasmaProfile(PlasmaOp {
        clearance_z: c.clearance,
        top_z: c.top,
        bottom_z: c.bottom,
        kerf: None,
        comp: PlasmaComp::Computer,
        reversed: false,
        lead_in: 5.0,
        lead_out: 3.0,
        small_hole_dia: SMALL_HOLE_DIA,
        small_hole_feed: SMALL_HOLE_FEED,
        overburn: 0.0,
        feed: None,
        pierce_height: None,
        cut_height: None,
        pierce_delay: None,
        picks: crate::path_picks::PathPicks::default(),
        rules: crate::plasma::PathRules::default(),
        tabs: None,
        leads: crate::plasma::LeadPlan::default(),
        chain_overrides: Vec::new(),
        finish: crate::sheet::ContourFinish::default(),
    })
}

/// The generator's numbers from the op's and the world's.
///
/// `model_excess` is how much coarser than promised the model the part
/// silhouette is read from is (#1053): the kerf law gives it back.
pub fn plasma_params(op: &PlasmaOp, tool: &Tool, hs: &ResolvedHeights, model_excess: f64, file_tolerance: bool) -> Result<PlasmaParams, GenError> {
    if tool.kind != ToolKind::Torch {
        return Err(GenError::Invalid(format!(
            "a plasma profile mounts a plasma torch, not a {} - its diameter is the kerf width",
            tool.kind
        )));
    }
    if let Some(why) = tool.torch_refusal() {
        return Err(GenError::Invalid(why));
    }
    let (Some(top), Some(bottom)) = (hs.top, hs.bottom) else {
        return Err(GenError::Invalid("plasma profile: the plate's top and bottom must both resolve".into()));
    };
    if !(top.is_finite() && bottom.is_finite()) || bottom > top {
        return Err(GenError::Invalid(format!(
            "plasma profile: the plate's bottom ({bottom:.3}) stands above its top ({top:.3})"
        )));
    }
    Ok(PlasmaParams {
        kerf: op.kerf.unwrap_or(tool.diameter),
        control_comp: op.comp == PlasmaComp::Control,
        reversed: op.reversed,
        lead_in: op.lead_in,
        lead_out: op.lead_out,
        small_hole_dia: op.small_hole_dia,
        small_hole_feed: op.small_hole_feed,
        overburn: op.overburn,
        thickness: top - bottom,
        feed: op.feed,
        clearance_z: hs.clearance,
        cut_z: top + op.cut_height.unwrap_or(0.0),
        pierce_height: op.pierce_height,
        cut_height: op.cut_height,
        pierce_delay: op.pierce_delay,
        model_excess,
        file_tolerance,
        rules: op.rules.clone(),
        tabs: op.tabs.as_ref().map(super::types::JetTabsOp::to_sheet),
        leads: op.leads.clone(),
        finish: op.finish,
    })
}

/// Generate: `picks` is the picked contours (closed rings, open runs)
/// when the source is a selection; otherwise `base` - the model's
/// through-silhouette - is cut whole, every ring of it a contour. The
/// kerf may never reach `facets`' silhouette, judged with that model's
/// excess given back (#1053). `plate` reads the outline of the setup's
/// stock; it is called only for an edge start (#4586).
pub(super) struct PlasmaInput {
    pub(super) sketch: Option<super::plasma_sketch::SketchPlasmaPlan>,
    pub(super) picks: Option<(Vec<Loop>, Vec<Vec<Point2>>)>,
}

pub(super) fn generate_plasma(
    op: &PlasmaOp,
    tool: &Tool,
    hs: &ResolvedHeights,
    input: PlasmaInput,
    base: impl FnOnce() -> Result<Region, GenError>,
    (facets, model_excess, file_tolerance): (&[Triangle], f64, bool),
    plate: impl FnOnce() -> Option<Region>,
) -> Result<(Toolpath, Vec<Warning>), GenError> {
    let p = plasma_params(op, tool, hs, model_excess, file_tolerance)?;
    let part = if facets.is_empty() {
        Region::empty()
    } else {
        slice::project(facets, FOOTPRINT_SAMPLES)
            .map_err(|e| GenError::Invalid(format!("plasma profile: the part's silhouette is unreadable: {e}")))?
    };
    let (loops, chains, loop_overrides, notes) = match input.sketch {
        Some(plan) => {
            super::plasma_sketch::validate_plan(&plan, p.control_comp)?;
            (plan.loops, plan.chains, plan.loop_overrides, plan.notes)
        }
        None => {
            let (loops, chains) = match input.picks {
                Some(geom) => geom,
                None => (base()?.loops().to_vec(), Vec::new()),
            };
            (loops, chains, Vec::new(), Vec::new())
        }
    };
    // #3334: the operation's start and exit picks, in model XY.
    // #4586: an edge start leads in from off the plate (the stock outline).
    let plate = if op.leads.edge_start { plate() } else { None };
    let mut path = plasma_profile_with_overrides(&loops, &chains, &loop_overrides, &part, &p, &op.picks, plate.as_ref())?;
    if !notes.is_empty() {
        let mut combined = notes;
        combined.extend(path.notes);
        path.notes = combined;
    }
    Ok((path, Vec::new()))
}

/// The lead door with the mounted torch (#4586): a Plasma Profile whose
/// kerf is the torch's own is judged against that torch's diameter when
/// it is made, edited or re-tooled. `None` for every other kind, for a
/// tool that is no torch, and for sane leads.
#[must_use]
pub fn torch_leads_refusal(params: &OpParams, tool: Option<&Tool>) -> Option<String> {
    let OpParams::PlasmaProfile(op) = params else { return None };
    let torch = tool.filter(|t| t.kind == ToolKind::Torch).map(|t| t.diameter);
    op.leads_refusal_with(torch)
}

/// [`torch_leads_refusal`] with the op's tool read from the world by
/// name: the command door of every make, edit and re-tool.
pub fn torch_gate(world: &flecs_ecs::prelude::World, params: &OpParams, tool: &str) -> Result<(), String> {
    let def = crate::model::find_by_name(world, tool).and_then(|e| crate::model::tool_of(world, &e));
    torch_leads_refusal(params, def.as_ref()).map_or(Ok(()), Err)
}

/// Convert `<num> mm` lengths and `X<num>` / `Y<num>` coordinates inside a
/// plasma refusal message from millimetres to inches (#9560).
pub fn err_in_inches(err: GenError) -> GenError {
    match err {
        GenError::Invalid(msg) => GenError::Invalid(format_plasma_error_in_inches(&msg)),
        other => other,
    }
}

/// Rewrite `<num> mm` and `X<num>` / `Y<num>` tokens from mm to inches (3 decimals).
pub fn format_plasma_error_in_inches(msg: &str) -> String {
    let mut out = String::with_capacity(msg.len() + 8);
    let bytes = msg.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let prev_is_ident = i > 0 && (bytes[i - 1].is_ascii_alphanumeric() || bytes[i - 1] == b'_');
        if !prev_is_ident && (bytes[i] == b'X' || bytes[i] == b'Y') {
            let start = i + 1;
            let end = scan_number(bytes, start);
            if end > start
                && let Ok(val) = msg[start..end].parse::<f64>()
                && val.is_finite()
            {
                out.push(bytes[i] as char);
                out.push_str(&format!("{:.3} in", val / crate::units::MM_PER_INCH));
                i = end;
                continue;
            }
        }
        let end = scan_number(bytes, i);
        if end > i
            && !prev_is_ident
            && msg[end..].starts_with(" mm")
            && let Ok(val) = msg[i..end].parse::<f64>()
            && val.is_finite()
        {
            out.push_str(&format!("{:.3} in", val / crate::units::MM_PER_INCH));
            i = end + 3;
            continue;
        }
        let ch = msg[i..].chars().next().unwrap_or('\0');
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

fn scan_number(bytes: &[u8], start: usize) -> usize {
    let mut i = start;
    if i < bytes.len() && (bytes[i] == b'-' || bytes[i] == b'+') {
        i += 1;
    }
    let digits_start = i;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        i += 1;
    }
    if i == digits_start {
        return start;
    }
    if i < bytes.len() && bytes[i] == b'.' {
        let frac_start = i + 1;
        let mut j = frac_start;
        while j < bytes.len() && bytes[j].is_ascii_digit() {
            j += 1;
        }
        if j > frac_start {
            i = j;
        }
    }
    i
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inch_unit_rewrites_plasma_refusal_lengths_and_coordinates() {
        let mm = "plasma profile: contour C0 (at X25.40 Y50.80) is a slot or narrow opening about 1.016 mm wide - narrower than the kerf (1.524 mm); the torch cannot cut it without cutting the part";
        let inch = format_plasma_error_in_inches(mm);
        assert!(inch.contains("X1.000 in") && inch.contains("Y2.000 in"), "{inch}");
        assert!(inch.contains("0.040 in wide") && inch.contains("(0.060 in)"), "{inch}");
        assert!(!inch.contains(" mm"), "{inch}");

        let hole = "contour C0 is a hole of about Ø0.113 mm - smaller than the kerf (0.200 mm)";
        let hole_in = format_plasma_error_in_inches(hole);
        assert!(hole_in.contains("Ø0.004 in") && hole_in.contains("(0.008 in)") && !hole_in.contains(" mm"), "{hole_in}");
    }

    #[test]
    fn inch_document_generates_plasma_kerf_refusal_in_inches() {
        use crate::commands::{AddTool, CreateOperation, CreateSetup, GenerateOperation, ImportModel, LoadMachine, SetUnits};
        use crate::geometry::{Mesh, Point3, Triangle};
        use crate::operation::SrcRef;
        use crate::tools::torch_tool;
        use crate::units::Unit;

        let world = crate::world::new_world();
        let mut h = crate::commands::History::default();
        h.execute(&world, LoadMachine::builtin(&world, "Tormach 1300PL").expect("mounts"));
        // Build a 101.6 x 76.2 x 5 mm plate with a hole at (50.8, 38.1), radius 2 mm.
        let (hx, hy, hr) = (50.8_f64, 38.1_f64, 2.0_f64);
        let mut faces = Vec::new();
        let mut quad = |a, b, c, d| {
            faces.push(Triangle::new(a, b, c));
            faces.push(Triangle::new(a, c, d));
        };
        let n = 16;
        for i in 0..n {
            let a0 = std::f64::consts::TAU * (i as f64 / n as f64);
            let a1 = std::f64::consts::TAU * ((i + 1) as f64 / n as f64);
            let p = |a: f64, r: f64, z: f64| Point3::new(hx + r * a.cos(), hy + r * a.sin(), z);
            quad(p(a0, hr, 5.0), p(a0, 20.0, 5.0), p(a1, 20.0, 5.0), p(a1, hr, 5.0));
            quad(p(a0, hr, 0.0), p(a1, hr, 0.0), p(a1, 20.0, 0.0), p(a0, 20.0, 0.0));
            quad(p(a0, hr, 5.0), p(a1, hr, 5.0), p(a1, hr, 0.0), p(a0, hr, 0.0));
            quad(p(a0, 20.0, 0.0), p(a1, 20.0, 0.0), p(a1, 20.0, 5.0), p(a0, 20.0, 5.0));
        }
        h.execute(&world, ImportModel::from_mesh("plate", Mesh::from_facets(faces)));
        h.execute(&world, CreateSetup::new(&world, None, None).expect("setup"));
        h.execute(&world, AddTool::new(&world, "T1", torch_tool(1.5)).expect("torch"));
        h.execute(&world, SetUnits::new(&world, Unit::Inches).expect("units"));
        let OpParams::PlasmaProfile(mut op) = crate::operation::seed_params(crate::operation::OpType::PlasmaProfile.ordinal()) else {
            panic!("plasma seed");
        };
        op.clearance_z = crate::operation::Height::fixed(25.0);
        op.top_z = crate::operation::Height::fixed(5.0);
        op.bottom_z = crate::operation::Height::fixed(0.0);
        op.kerf = Some(12.7);
        h.execute(&world, CreateOperation::new(&world, "P1", "T1", SrcRef::Entity("plate".into()), OpParams::PlasmaProfile(op)).expect("op"));
        let err = GenerateOperation::new(&world, "P1").err().expect("refused").to_string();
        assert!(err.contains("0.500 in") && !err.contains(" mm"), "{err}");
    }
}
