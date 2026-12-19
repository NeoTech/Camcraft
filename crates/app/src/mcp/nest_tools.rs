//! The MCP Nest Sheet tool (#7284): lay out parts on rectangular sheets with the geometry
//! kernel's deterministic nesting solver (`camcraft_geometry::nesting::nest`, #2158), and
//! return the placements. Stateless and read only: no command, no undo step, nothing saved
//! on the document — the caller decides what to do with the layout. The persisted nest
//! entity, its undoable commands and per-sheet setups are #2160's scope.
//!
//! Provenance: our own tool surface over this repo's nesting solver; the sheet spacing rules
//! are the solver's (`cut_width` is kerf or router cutter diameter, inflated per cut side).

use super::setup_tools::obj;
use super::tools::Tool;
use crate::script::{Env, fnum};

use camcraft_geometry::geo2d::{Loop, Point2};
use camcraft_geometry::nesting::{
    ClearanceMode, CutSide, PartInput, RotationMode, SheetInput, nest,
};
use serde_json::{Map, Value, json};

pub(super) const TOOLS: &[Tool] = &[Tool {
    name: "nest_sheet",
    description: "Lay out flat parts on rectangular sheets with the deterministic true-shape nesting solver and return the placements. Give a sheet (width, height in mm; optional edge_margin, cut_width (kerf or router cutter diameter), part_gap (uncut material kept between adjacent cuts), allow_parts_in_holes (default true) and clearance_mode \"separate_cuts\" (default) or \"router_single_slot\") and parts: each with an outer loop as [[x, y], …] points in mm, an optional quantity (default 1), optional holes, cut_side (\"outside\" default, \"on_line\", \"inside\"), rotation_mode (\"orthogonal\" default: 0/90/180/270; \"locked\"; or \"fixed_step\" with rotation_step in degrees) and allow_mirror. Returns per-sheet placements (part_id, instance_index, tx, ty, angle_deg, mirrored, container_part), per-sheet and overall utilization, placed/requested counts per part, and unplaced parts with the solver's reason. Read only: changes nothing, saves nothing, no undo step. The spacing rules are process-blind: on a laser/plasma/waterjet sheet cut_width is the kerf and part_gap the bridge; on a milled plate cut_width is the cutter diameter and part_gap the web between parts.",
    schema: s_nest_sheet,
    run: run_nest_sheet,
}];

fn num(a: &Map<String, Value>, key: &str) -> Result<Option<f64>, String> {
    match a.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Number(n)) => n
            .as_f64()
            .map(Some)
            .ok_or_else(|| format!("\"{key}\" {n} is not a number")),
        Some(other) => Err(format!("\"{key}\" must be a number in mm, got {other}")),
    }
}

fn need(a: &Map<String, Value>, key: &str) -> Result<f64, String> {
    num(a, key)?.ok_or_else(|| format!("\"{key}\" is required (mm)"))
}

fn word<'a>(a: &'a Map<String, Value>, key: &str) -> Result<Option<&'a str>, String> {
    match a.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) => Ok(Some(s)),
        Some(other) => Err(format!("\"{key}\" must be a word, got {other}")),
    }
}

fn flag(a: &Map<String, Value>, key: &str, default: bool) -> Result<bool, String> {
    match a.get(key) {
        None | Some(Value::Null) => Ok(default),
        Some(Value::Bool(b)) => Ok(*b),
        Some(other) => Err(format!("\"{key}\" must be true or false, got {other}")),
    }
}

fn check_keys(obj: &Map<String, Value>, allowed: &[&str], what: &str) -> Result<(), String> {
    if let Some(k) = obj.keys().find(|k| !allowed.contains(&k.as_str())) {
        return Err(format!(
            "{what} has \"{k}\", which nest_sheet does not take"
        ));
    }
    Ok(())
}

fn point(v: &Value, what: &str) -> Result<Point2, String> {
    let pair = v
        .as_array()
        .ok_or_else(|| format!("{what} points are [x, y] pairs, got {v}"))?;
    if pair.len() != 2 {
        return Err(format!("{what} points are [x, y] pairs, got {v}"));
    }
    let coord = |c: &Value| {
        c.as_f64()
            .filter(|n| n.is_finite())
            .ok_or_else(|| format!("{what} point coordinates are finite numbers, got {c}"))
    };
    Ok(Point2::new(coord(&pair[0])?, coord(&pair[1])?))
}

fn loop_of(v: &Value, what: &str) -> Result<Loop, String> {
    let items = v
        .as_array()
        .ok_or_else(|| format!("{what} is a list of [x, y] points, got {v}"))?;
    let mut points: Vec<Point2> = items
        .iter()
        .map(|p| point(p, what))
        .collect::<Result<Vec<_>, _>>()?;
    // A caller may repeat the first point at the end to close the loop; the solver's loops
    // carry no repeated closing point.
    while points.len() > 1 {
        let (first, last) = (points[0], points[points.len() - 1]);
        if (first.x - last.x).hypot(first.y - last.y) <= 1e-9 {
            points.pop();
        } else {
            break;
        }
    }
    Loop::new(points).map_err(|e| format!("{what}: {e}"))
}

fn sheet_of(a: &Map<String, Value>) -> Result<SheetInput, String> {
    let Value::Object(sheet) = a.get("sheet").cloned().unwrap_or(Value::Null) else {
        return Err("\"sheet\" is required: {width, height} in mm".into());
    };
    check_keys(
        &sheet,
        &[
            "width",
            "height",
            "edge_margin",
            "cut_width",
            "part_gap",
            "allow_parts_in_holes",
            "clearance_mode",
        ],
        "the sheet",
    )?;
    let clearance_mode = match word(&sheet, "clearance_mode")? {
        None | Some("separate_cuts") => ClearanceMode::SeparateCuts,
        Some("router_single_slot") => ClearanceMode::RouterSingleSlot,
        Some(other) => {
            return Err(format!(
                "\"clearance_mode\" '{other}' is not separate_cuts or router_single_slot"
            ));
        }
    };
    Ok(SheetInput {
        width: need(&sheet, "width")?,
        height: need(&sheet, "height")?,
        edge_margin: num(&sheet, "edge_margin")?.unwrap_or(0.0),
        cut_width: num(&sheet, "cut_width")?.unwrap_or(0.0),
        part_gap: num(&sheet, "part_gap")?.unwrap_or(0.0),
        allow_parts_in_holes: flag(&sheet, "allow_parts_in_holes", true)?,
        clearance_mode,
    })
}

fn part_of(v: &Value, index: usize) -> Result<PartInput, String> {
    let Value::Object(obj) = v else {
        return Err(format!(
            "part {} must be an object with an outer loop",
            index + 1
        ));
    };
    check_keys(
        obj,
        &[
            "id",
            "quantity",
            "outer",
            "holes",
            "cut_side",
            "rotation_mode",
            "rotation_step",
            "allow_mirror",
        ],
        &format!("part {}", index + 1),
    )?;
    let id = match word(obj, "id")? {
        Some(s) if !s.trim().is_empty() => s.to_owned(),
        Some(_) => return Err(format!("part {} id must not be blank", index + 1)),
        None => format!("part{}", index + 1),
    };
    let quantity = match obj.get("quantity") {
        None | Some(Value::Null) => 1,
        Some(q) => q
            .as_u64()
            .filter(|n| *n >= 1)
            .map(|n| n as usize)
            .ok_or_else(|| {
                format!("part '{id}' quantity must be a whole number above 0, got {q}")
            })?,
    };
    let outer = obj
        .get("outer")
        .ok_or_else(|| format!("part '{id}' needs an outer loop [[x, y], …]"))?;
    let outer = loop_of(outer, &format!("part '{id}' outer"))?;
    let mut holes = Vec::new();
    if let Some(h) = obj.get("holes") {
        let loops = h
            .as_array()
            .ok_or_else(|| format!("part '{id}' holes must be a list of loops"))?;
        for (n, hole) in loops.iter().enumerate() {
            holes.push(loop_of(hole, &format!("part '{id}' hole {}", n + 1))?);
        }
    }
    let cut_side = match word(obj, "cut_side")? {
        None | Some("outside") => CutSide::Outside,
        Some("on_line") => CutSide::OnLine,
        Some("inside") => CutSide::Inside,
        Some(other) => {
            return Err(format!(
                "part '{id}' cut_side '{other}' is not outside, on_line or inside"
            ));
        }
    };
    let rotation_mode = match word(obj, "rotation_mode")? {
        None | Some("orthogonal") => RotationMode::Orthogonal,
        Some("locked") => RotationMode::Locked,
        Some("fixed_step") => {
            let step = num(obj, "rotation_step")?.ok_or_else(|| {
                format!("part '{id}' rotation_step is required with rotation_mode fixed_step")
            })?;
            RotationMode::FixedStep(step)
        }
        Some(other) => {
            return Err(format!(
                "part '{id}' rotation_mode '{other}' is not locked, orthogonal or fixed_step"
            ));
        }
    };
    Ok(PartInput::closed(id, quantity, outer, holes)
        .with_cut_side(cut_side)
        .with_rotation(rotation_mode)
        .with_mirror(flag(obj, "allow_mirror", false)?))
}

fn run_nest_sheet(_env: &mut Env, a: &Map<String, Value>) -> Result<Value, String> {
    let sheet = sheet_of(a)?;
    let items = a
        .get("parts")
        .and_then(Value::as_array)
        .ok_or_else(|| "\"parts\" is required: a list of {outer, quantity?} parts".to_owned())?;
    if items.is_empty() {
        return Err("\"parts\" needs at least one part".into());
    }
    if items.len() > 256 {
        return Err(format!(
            "\"parts\" lists {} profiles, at most 256",
            items.len()
        ));
    }
    let parts: Vec<PartInput> = items
        .iter()
        .enumerate()
        .map(|(i, p)| part_of(p, i))
        .collect::<Result<Vec<_>, _>>()?;
    let report = nest(&sheet, &parts).map_err(|e| e.to_string())?;
    Ok(json!({
        "sheet_count": report.sheet_count,
        "total_requested": report.total_requested,
        "total_placed": report.total_placed,
        "requested_counts": report.requested_counts,
        "placed_counts": report.placed_counts,
        "overall_utilization_pct": fnum(report.overall_utilization_pct),
        "unplaced": report.unplaced.iter().map(|u| json!({
            "part_id": u.part_id, "quantity": u.quantity, "reason": u.reason,
        })).collect::<Vec<_>>(),
        "sheets": report.sheets.iter().map(|sheet| json!({
            "sheet_index": sheet.sheet_index,
            "utilization_pct": fnum(sheet.utilization_pct),
            "placed_counts": sheet.placed_counts,
            "placements": sheet.placements.iter().map(|p| json!({
                "part_id": p.part_id,
                "instance_index": p.instance_index,
                "tx": fnum(p.tx),
                "ty": fnum(p.ty),
                "angle_deg": fnum(p.angle_deg),
                "mirrored": p.mirrored,
                "container_part": p.container_part.as_ref().map(|(id, n)| json!([id, n])),
            })).collect::<Vec<_>>(),
        })).collect::<Vec<_>>(),
    }))
}

fn s_nest_sheet() -> Value {
    let point = json!({
        "type": "array", "items": { "type": "number" }, "minItems": 2, "maxItems": 2,
        "description": "One [x, y] point in mm.",
    });
    obj(
        json!({
            "sheet": {
                "type": "object",
                "description": "The rectangular sheet to lay out on.",
                "properties": {
                    "width": { "type": "number", "description": "Sheet width in mm." },
                    "height": { "type": "number", "description": "Sheet height in mm." },
                    "edge_margin": { "type": "number", "description": "Unusable margin inside every sheet edge, mm. Default 0." },
                    "cut_width": { "type": "number", "description": "Kerf (laser/plasma/waterjet) or router cutter diameter, mm. Default 0." },
                    "part_gap": { "type": "number", "description": "Uncut material kept between adjacent cut edges, mm (the bridge, or the web between milled parts). Default 0." },
                    "allow_parts_in_holes": { "type": "boolean", "description": "Place small parts inside usable holes of larger ones. Default true." },
                    "clearance_mode": { "type": "string", "enum": ["separate_cuts", "router_single_slot"], "description": "Separate kerf per part (default), or one shared cutter channel between neighbouring outside profiles." }
                },
                "required": ["width", "height"],
                "additionalProperties": false
            },
            "parts": {
                "type": "array",
                "description": "Part profiles to lay out. Geometry is used as given (the outer loop's position is its own; only rotation and translation are solved).",
                "items": {
                    "type": "object",
                    "properties": {
                        "id": { "type": "string", "description": "The part's name in the answer. Default: part1, part2, … in list order." },
                        "quantity": { "type": "integer", "minimum": 1, "description": "Copies to lay out. Default 1." },
                        "outer": { "type": "array", "items": point.clone(), "description": "The outer loop's points, [[x, y], …]." },
                        "holes": { "type": "array", "items": { "type": "array", "items": point.clone() }, "description": "Hole loops, each a list of [x, y] points." },
                        "cut_side": { "type": "string", "enum": ["outside", "on_line", "inside"], "description": "Side the cutter runs on relative to the profile. Default outside." },
                        "rotation_mode": { "type": "string", "enum": ["locked", "orthogonal", "fixed_step"], "description": "Allowed rotations: none, quarter turns (default), or every rotation_step degrees." },
                        "rotation_step": { "type": "number", "description": "Step in degrees for rotation_mode fixed_step." },
                        "allow_mirror": { "type": "boolean", "description": "Also try the mirrored profile. Default false." }
                    },
                    "required": ["outer"],
                    "additionalProperties": false
                }
            }
        }),
        &["sheet", "parts"],
    )
}
