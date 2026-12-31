//! #2221. Provenance: simulate_gcode's decimal T keys and the NC setup's Q3 boring edge.
use super::{NcSimOptions, Value, json};
use crate::nc_sim::BoreEdge;

pub(super) fn binding_schema() -> Value {
    json!({ "oneOf": [
        { "type": "string" },
        {
            "type": "object", "additionalProperties": false,
            "description": "Lathe only. A Q3 boring tool with a measured straight edge rounded at both ends with its nose radius.",
            "required": ["name", "edge_length_mm", "edge_angle_deg"],
            "properties": {
                "name": { "type": "string" },
                "edge_length_mm": { "type": "number", "exclusiveMinimum": 0, "description": "Straight tangent length in millimetres." },
                "edge_angle_deg": { "type": "number", "minimum": 0, "exclusiveMaximum": 90, "description": "From inward radial toward positive spindle Z." }
            }
        }
    ] })
}

pub(super) fn read(value: Option<&Value>, opts: &mut NcSimOptions) -> Result<(), String> {
    let Some(value) = value.filter(|v| !v.is_null()) else {
        return Ok(());
    };
    let map = value.as_object().ok_or("tool_map must be an object mapping decimal T numbers to document tool names")?;
    for (key, row) in map {
        let number = key
            .parse::<u32>()
            .ok()
            .filter(|n| n.to_string() == *key)
            .ok_or_else(|| format!("tool_map key '{key}' must be a decimal T number"))?;
        let name = if let Some(fields) = row.as_object() {
            let (Some(length_mm), Some(angle_deg)) = (row["edge_length_mm"].as_f64(), row["edge_angle_deg"].as_f64()) else {
                return Err(format!("tool_map T{number} requires numeric edge_length_mm and edge_angle_deg"));
            };
            if fields.len() != 3 || !(length_mm.is_finite() && length_mm > 0.0 && (0.0..90.0).contains(&angle_deg)) {
                return Err(format!(
                    "tool_map T{number} needs only a name, positive edge_length_mm and edge_angle_deg in [0, 90)"
                ));
            }
            opts.bore_edges.insert(number, BoreEdge { length_mm, angle_deg });
            row["name"].as_str()
        } else {
            row.as_str()
        };
        let name =
            name.filter(|s| !s.trim().is_empty()).ok_or_else(|| format!("tool_map T{number} must name a document tool"))?;
        opts.tool_map.push((number, name.to_owned()));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_binding_carries_only_the_named_stations_edge() {
        let mut opts = NcSimOptions::default();
        read(Some(&json!({"2":"Drill","3":{"name":"Bar","edge_length_mm":3.0,"edge_angle_deg":15.0}})), &mut opts)
            .expect("two styles of binding");
        assert_eq!(opts.tool_map, [(2, "Drill".into()), (3, "Bar".into())]);
        assert_eq!(opts.bore_edges.len(), 1);
        assert_eq!(opts.bore_edges.get(&3), Some(&BoreEdge { length_mm: 3.0, angle_deg: 15.0 }));
        for row in [
            json!({"name":"Bar","edge_length_mm":3}),
            json!({"name":"Bar","edge_length_mm":0,"edge_angle_deg":15}),
            json!({"name":"Bar","edge_length_mm":3,"edge_angle_deg":90}),
            json!({"name":"Bar","edge_length_mm":3,"edge_angle_deg":0,"other":1}),
        ] {
            assert!(read(Some(&json!({"3":row})), &mut NcSimOptions::default()).is_err());
        }
    }
}
