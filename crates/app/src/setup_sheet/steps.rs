//! The numbered steps for a new operator (#5911), made only from the
//! project data: a step that the data cannot support is left out, never
//! guessed.
//! Provenance: our own wording; machine-shop setup convention, behaviour
//! only.

use flecs_ecs::prelude::World;

use super::mm;
use crate::{model, setup, tool_list};

/// The steps of one setup, unnumbered, in the order of the job: load the
/// tools, set the zero point, run each tool's operations.
pub(super) fn steps(world: &World, ctx: Option<&str>) -> Vec<String> {
    let rows = tool_list::for_setup(world, ctx);
    let mut out = Vec::new();
    for row in &rows {
        if let Some(t) = model::find_by_name(world, &row.tool).and_then(|e| model::tool_of(world, &e)) {
            out.push(format!(
                "Load tool {}: {}, diameter {} mm, flute length {} mm.",
                row.tool,
                t.kind,
                mm(t.diameter),
                mm(t.flute_len)
            ));
        }
    }
    if setup::wcs_entity(world, ctx).is_some() {
        let words = crate::setup_origin::origin_words(world, ctx, &|v| format!("{} mm", mm(v)));
        out.push(format!("Set the work offset {}. Zero point: {words}.", setup::wcs_name(world, ctx)));
    }
    for row in &rows {
        out.push(format!(
            "Run {} with tool {}. Estimated time {} min.",
            row.ops.join(", "),
            row.tool,
            super::minutes(row.minutes)
        ));
    }
    out
}

/// The steps block of one setup's sheet: a title and the numbered steps,
/// or nothing when the data supports no step.
pub(super) fn render_steps(world: &World, ctx: Option<&str>) -> String {
    let list = steps(world, ctx);
    if list.is_empty() {
        return String::new();
    }
    let mut out = String::from("\nSTEPS FOR A NEW OPERATOR (from the project data only)\n");
    for (i, s) in list.iter().enumerate() {
        out.push_str(&format!("  {}. {s}\n", i + 1));
    }
    out
}
