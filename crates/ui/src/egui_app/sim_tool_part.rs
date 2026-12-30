//! Simulated tool geometry and holder/insert shading classes for `world::collect`.
//! Provenance: our own code, split out of `world.rs` over `nc::scene` and `sim_tool_body`.

use camcraft_app::geometry::{Point3, Triangle};
use camcraft_app::model;
use camcraft_app::sim_machine_view::{PlayTurn, play_turn, turned_tool};
use camcraft_app::tool_body::BodyFrame;

use crate::interact::ftoz;
use crate::state::State;
use crate::tool_display::{flutes::Cutter, lathe_classes, spindle_at};
use crate::viewport::{GpuPart, TOOL_HOLDER_CLASS};

/// The operation at the playhead with its tool tip and axis, when the
/// transport is up on this document's timeline; the frame's work turn
/// (`sim_machine_view::play_turn`, #6327), if any.
type ToolPose<'a> = Option<(&'a str, [f64; 3], [f64; 3], Option<PlayTurn>)>;

/// #371, #743: pose the judged tool and holder at the transport's tip and
/// axis, including when paused. A lathe body (#1038) uses the turning frame.
/// An insert without a model has only the tip marker. External NC programs
/// own their mapped tools, including those never added to the document.
pub(super) fn build(state: &State) -> Option<GpuPart> {
    let (tris, classes) = posed(state)?;
    Some(to_part(&tris, classes))
}

#[cfg(test)]
pub(crate) fn sim_tool_tris(state: &State) -> Option<Vec<Triangle>> {
    posed(state).map(|(tris, _)| tris)
}

fn posed(state: &State) -> Option<(Vec<Triangle>, Vec<f32>)> {
    // A poisoned lock only means a draw panicked mid-update: the cache
    // is display data, rebuilt from the world, so it is safe to reuse.
    let mut cache = state.sim_tool_cache.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some(play) = &state.nc.play {
        cache.clear();
        let (tris, classes) = play.scene.posed_part(play.script.at(state.sim?.t))?;
        return Some((tris, classes.as_ref().to_vec()));
    }
    let Some((op, tip, axis, work)) = sim_tool_pose(state) else {
        cache.clear();
        return None;
    };
    // #4266: on a work-turning rotary the machine turns the WORK about
    // its axis line and the spindle stays vertical - the pose is read
    // in the machine frame, the same turn the gate's posed-steel laws
    // judge with, the machine's A at the frame (#6327).
    let (tip, axis) =
        if let Some(PlayTurn::Turned { work, angle }) = work { turned_tool(tip, &work, angle) } else { (tip, axis) };
    let name = model::find_by_name(&state.world, op).and_then(|e| model::operation_of(&state.world, &e)).map(|o| o.tool)?;
    let tool = model::find_by_name(&state.world, &name).and_then(|e| model::tool_of(&state.world, &e))?;
    if let Some(cutter) = Cutter::of(&tool)
        && let Ok(Some(outline)) = camcraft_app::sim_tool_body::for_operation(&state.world, op)
        && let Some((tris, classes)) = state.frame_cache.flute_mesh.posed(cutter, outline, tip, axis)
    {
        cache.clear();
        return Some((tris, classes.as_ref().to_vec()));
    }
    let tris = cache.posed(&state.world, op, tip, axis)?;
    let classes = if let Some(body) = camcraft_app::sim_lathe_body::lathe_body(&state.world, &name) {
        match &body.frame {
            BodyFrame::Lathe { zone, .. } if body.facets.len() == tris.len() => {
                lathe_classes(&body.facets, zone.map(|z| (z.lo, z.hi))).as_ref().to_vec()
            }
            _ => vec![TOOL_HOLDER_CLASS; tris.len() * 3],
        }
    } else {
        let height = |p: Point3| (p.x - tip[0]) * axis[0] + (p.y - tip[1]) * axis[1] + (p.z - tip[2]) * axis[2];
        spindle_at(&tris, &tool, height).as_ref().to_vec()
    };
    Some((tris, classes))
}

fn to_part(tris: &[Triangle], classes: Vec<f32>) -> GpuPart {
    let verts = tris.iter().flat_map(|t| [t.a, t.b, t.c].map(|p| [ftoz(p.x), ftoz(p.y), ftoz(p.z)])).collect();
    GpuPart { source: None, verts, selected: false, stock: false, fill: false, classes }
}

fn sim_tool_pose(state: &State) -> ToolPose<'_> {
    let sim = state.sim?;
    let (version, sc) = state.sim_script_cache.as_ref()?;
    if *version != state.doc_version || sc.is_empty() {
        return None;
    }
    let f = sc.at(sim.t);
    let op = sc.ops.get(f.op?)?;
    Some((op.as_str(), [f.pos.x, f.pos.y, f.pos.z], f.axis, play_turn(sc, sim.t)))
}
