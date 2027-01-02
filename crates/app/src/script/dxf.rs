//! `cam.importDxf` and the profile view (#1862): place a DXF drawing on
//! a setup's stock through the undoable `ImportDxf`, and say what was
//! read - units, layers, chains and skipped entities. The MCP tools
//! `import_dxf`, `move_dxf_profile` and `get_job` read the same view.
//!
//! Provenance: our own verb over this repo's `ImportDxf` command.

use super::{arg_str, fnum, only_keys, Env};

use crate::commands::{DxfOptions, ImportDxf, ImportSvg};
use crate::sketch;
use crate::units::Unit;
use camcraft_geometry::drawing;

use flecs_ecs::prelude::World;
use serde_json::{json, Value};
use std::path::PathBuf;

/// The unit word of a DXF unit: `mm`, `in`, else its lower-case name.
pub(crate) fn unit_word(unit: drawing::Unit) -> String {
    match unit {
        drawing::Unit::Millimeters => "mm".into(),
        drawing::Unit::Inches => "in".into(),
        other => format!("{other:?}").to_lowercase(),
    }
}

/// One placed profile as data; `None` when the name wears none.
pub(crate) fn profile_view(world: &World, name: &str) -> Option<Value> {
    let (entity, profile) = sketch::find(world, name)?;
    let data = &profile.data;
    let units = data.units();
    let chains = data.chains();
    let skipped = data.skipped_total();
    let (x, y, angle) = crate::model::transform_of(world, &entity).and_then(sketch::face_placement).unwrap_or_default();
    let pose = sketch::world_pose(world, &entity);
    let warning = sketch::off_stock_warning(world, name);
    let stated = match units.stated {
        drawing::Units::Known(u) => json!(unit_word(u)),
        drawing::Units::MissingOrUnitless => Value::Null,
        drawing::Units::Unsupported(code) => json!(format!("$INSUNITS {code}")),
    };
    let prims = data.primitives();
    let rejected_details: Vec<Value> = chains
        .rejected
        .iter()
        .map(|r| {
            let at = r.primitives.first().and_then(|&i| prims.get(i)).map(|p| match p.entity() {
                drawing::Entity2D::Line { start, .. } => [fnum(start.x), fnum(start.y)],
                drawing::Entity2D::Arc { center, .. } | drawing::Entity2D::Circle { center, .. } => [fnum(center.x), fnum(center.y)],
            });
            json!({ "layer": r.layer, "at": at, "error": r.error.to_string() })
        })
        .collect();
    Some(json!({
        "profile": name,
        "setup": profile.setup,
        "units": {
            "stated": stated,
            "used": unit_word(units.applied),
            "from": if units.overridden() { "caller" } else { "file" },
            "mm_per_unit": fnum(units.applied.millimeters_per_unit()),
        },
        "layers": data.layers(),
        "primitives": data.primitives().len(),
        "join_tol": fnum(data.join_tolerance()),
        "chains": { "closed": chains.closed.len(), "open": chains.open.len(), "rejected": chains.rejected.len() },
        "rejected_details": rejected_details,
        "skipped": data.summary().skipped,
        "skipped_total": skipped,
        "bounds": data.bounds().map(|(lo, hi)| json!({ "min": [fnum(lo.x), fnum(lo.y)], "max": [fnum(hi.x), fnum(hi.y)] })),
        // On the top face of the setup's stock, from the stock origin.
        "placement": { "x": fnum(x), "y": fnum(y), "angle": fnum(angle) },
        // Where that is in the setup's frame; null while the setup has no stock.
        "origin": pose.map(|p| vec![fnum(p.pos.x), fnum(p.pos.y), fnum(p.pos.z)]),
        "rotation": pose.map(|p| p.rot.iter().map(|v| fnum(*v)).collect::<Vec<_>>()),
        // #3194: the dimensions a recipe profile was made from; null on a drawing or a text.
        "recipe": profile.recipe.map(crate::project::RecipeDto::from),
        "warning": warning,
    }))
}

/// `cam.importDxf(path, options?)` - place a DXF drawing as a profile on
/// the stock of a setup (`setup`; the active one by default). `units`
/// is `"mm"` or `"in"`: it wins over the file's `$INSUNITS`, and a file
/// that states no unit refuses by name without it. `join_tol` is the
/// chaining tolerance in mm; `name` names the profile (the file's stem by
/// default). One undo step. The reply states the units used and the
/// skipped entities.
pub(crate) fn v_import_dxf(env: &mut Env, args: Vec<Value>) -> Result<Value, String> {
    let (path, setup, options) = import_args(&args, "importDxf", "a DXF path")?;
    let cmd = ImportDxf::new(env.session.world(), setup.as_deref(), &path, &options).map_err(|e| e.to_string())?;
    let name = cmd.name().to_owned();
    env.session.execute(cmd);
    placed(env, &name, "DXF")
}

/// `cam.importSvg(path, options?)` (#1880) - place an SVG drawing as a
/// profile, with `importDxf`'s options. `units` is the unit of one drawing
/// unit of a file that states no physical size; such a file refuses by name
/// without it, and a file that states its size refuses it. One undo step.
pub(crate) fn v_import_svg(env: &mut Env, args: Vec<Value>) -> Result<Value, String> {
    let (path, setup, options) = import_args(&args, "importSvg", "an SVG path")?;
    let cmd = ImportSvg::new(env.session.world(), setup.as_deref(), &path, &options).map_err(|e| e.to_string())?;
    let name = cmd.name().to_owned();
    env.session.execute(cmd);
    placed(env, &name, "SVG")
}

/// The path, the setup and the options of an import verb.
fn import_args(args: &[Value], verb: &str, what: &str) -> Result<(PathBuf, Option<String>, DxfOptions), String> {
    let path = PathBuf::from(arg_str(args, 0, what)?);
    if args.len() > 2 {
        return Err(format!("{verb} takes a path and one options object, got {} arguments", args.len()));
    }
    let given = match args.get(1) {
        None | Some(Value::Null) => Default::default(),
        Some(v) => only_keys(v, &["setup", "units", "join_tol", "name"])?,
    };
    let text = |key: &str| match given.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) => Ok(Some(s.clone())),
        Some(other) => Err(format!("\"{key}\" must be a string, got {other}")),
    };
    let units = match text("units")?.as_deref() {
        None => None,
        Some("mm") => Some(Unit::Millimeters),
        Some("in") => Some(Unit::Inches),
        Some(other) => return Err(format!("\"units\" must be \"mm\" or \"in\", not \"{other}\"")),
    };
    let join_tolerance = match given.get("join_tol") {
        None | Some(Value::Null) => None,
        Some(v) => Some(v.as_f64().ok_or_else(|| format!("\"join_tol\" must be a number in mm, got {v}"))?),
    };
    Ok((path, text("setup")?, DxfOptions { units, join_tolerance, name: text("name")? }))
}

/// Append the profile's off-stock warning to an import summary string, if present.
pub(crate) fn append_warning_summary(mut summary: String, view: &Value) -> String {
    if let Some(warning) = view["warning"].as_str() {
        summary.push_str(&format!("; warning: {warning}"));
    }
    summary
}

/// The view of a profile that just landed, with its one-line summary.
fn placed(env: &Env, name: &str, kind: &str) -> Result<Value, String> {
    placed_in(env.session.world(), name, kind)
}

fn placed_in(world: &World, name: &str, kind: &str) -> Result<Value, String> {
    let mut out = profile_view(world, name).ok_or_else(|| format!("the {kind} profile '{name}' did not land"))?;
    let used = out["units"]["used"].as_str().unwrap_or_default().to_owned();
    let mut summary = format!(
        "'{name}' placed on the stock top: {} primitives read in {used}, {} closed and {} open chains, {} rejected, {} entities skipped",
        out["primitives"], out["chains"]["closed"], out["chains"]["open"], out["chains"]["rejected"], out["skipped_total"],
    );
    if let Some(details) = out["rejected_details"].as_array().filter(|d| !d.is_empty()) {
        const MAX_SHOWN: usize = 10;
        let items: Vec<String> = details
            .iter()
            .take(MAX_SHOWN)
            .map(|d| {
                let layer = d["layer"].as_str().unwrap_or("?");
                let err = d["error"].as_str().unwrap_or("?");
                match d["at"].as_array().and_then(|a| Some((a.first()?.as_f64()?, a.get(1)?.as_f64()?))) {
                    Some((x, y)) => format!("layer '{layer}' at ({x:.2}, {y:.2}): {err}"),
                    None => format!("layer '{layer}': {err}"),
                }
            })
            .collect();
        summary.push_str(&format!(" ({}", items.join("; ")));
        if details.len() > MAX_SHOWN {
            summary.push_str(&format!("; ... and {} more", details.len() - MAX_SHOWN));
        }
        summary.push(')');
    }
    out["summary"] = json!(append_warning_summary(summary, &out));
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::{CreateSetup, History, SetStock};
    use crate::stock::StockShape;

    #[test]
    fn dxf_import_summary_names_rejected_piece_place_and_reason() {
        let dxf = concat!(
            "0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n",
            "0\nSECTION\n2\nENTITIES\n",
            // Three lines sharing (10, 20): a branching vertex rejected by chaining.
            "0\nLINE\n8\n0\n10\n10\n20\n20\n11\n30\n21\n20\n",
            "0\nLINE\n8\n0\n10\n10\n20\n20\n11\n10\n21\n40\n",
            "0\nLINE\n8\n0\n10\n10\n20\n20\n11\n0\n21\n20\n",
            "0\nENDSEC\n0\nEOF\n",
        );
        let mut session = crate::script::Session::new();
        let mut h = History::default();
        h.execute(session.world(), CreateSetup::new(session.world(), None, None).expect("setup"));
        h.execute(session.world(), SetStock::new(session.world(), StockShape::Box { dx: 100.0, dy: 100.0, dz: 10.0 }, Default::default()).expect("stock"));
        let cmd = ImportDxf::from_bytes(session.world(), Some("Setup1"), "branch.dxf", dxf.as_bytes(), &DxfOptions::default()).expect("import");
        let name = cmd.name().to_owned();
        session.execute(cmd);
        let out = placed_in(session.world(), &name, "DXF").expect("summary");
        let summary = out["summary"].as_str().expect("summary string");
        assert!(summary.contains("1 rejected") && summary.contains("layer '0'") && summary.contains("at ("), "{summary}");
        assert!(summary.contains("branch") || summary.contains("curve ends meet"), "{summary}");
    }
}
