//! Pattern-folder thread expansion and band-over messages for `tap_pair` (#10267).
//!
//! Provenance: ISO 724 / ISO 965-1 6H band messages and pattern-folder expansion
//! using this codebase's `pattern_folder::enabled_offsets` and `active_folder_of`.

use flecs_ecs::prelude::World;

use super::{Thread, super as op_mod, threads_of};
use crate::geo2d::Point2;
use crate::model;

/// Every unsuppressed internal thread in `here` (excluding `op_name`),
/// expanded across each thread operation's enabled pattern-folder copies.
pub(super) fn setup_threads(world: &World, op_name: &str, here: Option<String>) -> Vec<Thread> {
    crate::setup::operation_order(world)
        .into_iter()
        .filter(|(name, _)| name != op_name)
        .filter_map(|(name, e)| model::operation_of(world, &e).map(|op| (name, op)))
        // A suppressed thread is not posted: it cuts no thread, so it
        // pairs nothing (and its suppression moves the drill's stamp).
        .filter(|(_, op)| !op.suppressed && crate::setup::effective(world, op.setup.as_deref()) == here)
        .flat_map(|(name, op)| {
            let Some(t) = model::find_by_name(world, &op.tool).and_then(|t| model::tool_of(world, &t)) else {
                return Vec::new();
            };
            let low = op_mod::kinds::bottom_of(&op.params)
                .and_then(|h| op_mod::resolve_height(world, op.setup.as_deref(), Some(&op.src), h));
            let base = threads_of(&t, &op.params, low);
            shifts_of(world, &name)
                .into_iter()
                .flat_map(|s| {
                    base.iter().copied().map(move |th| Thread {
                        xy: Point2::new(th.xy.x + s[0], th.xy.y + s[1]),
                        z: [th.z[0] + s[2], th.z[1] + s[2]],
                        ..th
                    })
                })
                .collect()
        })
        .collect()
}

/// Where `op_name` cuts: its enabled pattern-folder shifts when in an
/// active folder, else its own place alone.
pub(super) fn shifts_of(world: &World, op_name: &str) -> Vec<[f64; 3]> {
    match crate::stock_sim::active_folder_of(world, op_name) {
        Some((_, def)) => crate::pattern_folder::enabled_offsets(&def).into_iter().map(|(_, s)| s).collect(),
        None => vec![[0.0; 3]],
    }
}

pub(super) fn over_note(t: Thread, d: f64, at: Point2, top: Option<f64>) -> String {
    let name = match t.insert {
        Some(n) => format!("the STI hole of a {} x {} insert", (n * 100.0).round() / 100.0, t.pitch),
        None => format!("M{} x {}", (t.major * 100.0).round() / 100.0, t.pitch),
    };
    let band = top.map_or_else(|| "none in ISO 965-1 for this pitch".to_owned(), |top| format!("Ø{:.3} to Ø{top:.3}", t.wall()));
    format!(
        "the {d:.3} mm drill at ({:.3}, {:.3}) is larger than the tap drill band of {name} \
         ({band}, ISO 965-1 6H): it leaves too little thread, and is judged at its full diameter",
        at.x + 0.0,
        at.y + 0.0,
    )
}
