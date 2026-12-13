//! `simulate_gcode` (#2220): simulate an external NC program against the
//! live world's stock, tools, and setup via `nc_sim::simulate_nc_text`.

use std::path::Path;

use serde_json::{Map, Value, json};

use crate::nc_sim::{self, NcSimOptions};
use camcraft_gcode::ParseOptions;

use super::Env;

pub(super) fn schema() -> Value {
    json!({
        "type": "object",
        "required": ["path"],
        "properties": {
            "path": { "type": "string", "description": "Path to the NC / G-code file to simulate." },
            "dialect": { "type": "string", "description": "Optional G-code dialect name." },
            "tools": {
                "type": "object",
                "additionalProperties": { "type": "string" },
                "description": "Optional map from T-number (e.g. \"1\" or \"T1\") to tool name in the document."
            }
        }
    })
}

pub(super) fn run(env: &mut Env, a: &Map<String, Value>) -> Result<Value, String> {
    let raw_path = a
        .get("path")
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| "simulate_gcode: 'path' must be a non-empty string".to_owned())?;
    let path = Path::new(raw_path);
    let text = std::fs::read_to_string(path)
        .map_err(|e| format!("simulate_gcode: cannot read '{}': {e}", path.display()))?;

    let parse = ParseOptions::default();

    let mut opts = NcSimOptions {
        initial_position_known: true,
        ..Default::default()
    };
    if let Some(map) = a.get("tools").and_then(Value::as_object) {
        let mut bindings = Vec::new();
        for (k, v) in map {
            let t_num: u32 = k
                .trim_start_matches(['T', 't'])
                .parse()
                .map_err(|_| format!("simulate_gcode: invalid T number '{k}'"))?;
            let tool_name = v
                .as_str()
                .ok_or_else(|| format!("simulate_gcode: tool name for '{k}' must be a string"))?;
            bindings.push((t_num, tool_name.to_owned()));
        }
        opts.tool_map = bindings;
    }

    let report = nc_sim::simulate_nc_text(&env.world, &text, &parse, &opts)
        .map_err(|e| e.to_string())?;

    let sections: Vec<Value> = report
        .sections
        .iter()
        .map(|s| {
            json!({
                "index": s.index,
                "tool_number": s.tool_number,
                "first_line": s.first_line,
                "move_count": s.moves,
            })
        })
        .collect();
    let findings: Vec<Value> = report
        .findings
        .iter()
        .map(|f| {
            json!({
                "line": f.line,
                "kind": format!("{:?}", f.kind),
                "message": f.message,
            })
        })
        .collect();

    Ok(json!({
        "section_count": report.sections.len(),
        "sections": sections,
        "finding_count": report.findings.len(),
        "findings": findings,
        "tol": report.tol,
        "notes": report.notes,
    }))
}
