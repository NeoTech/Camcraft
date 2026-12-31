//! Simulated tool geometry and holder/insert shading classes for `world::collect`.
//! Provenance: our own code, split out of `world.rs` over `nc::scene` and `sim_tool_body`.

use camcraft_app::geometry::{Point3, Triangle};
use camcraft_app::model;
use camcraft_app::sim_machine_view::{PlayTurn, play_turn, turned_tool};
use camcraft_app::tool_body::BodyFrame;

use crate::interact::ftoz;
use crate::play_inspect::Tool;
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
pub(super) fn build(state: &State) -> impl Iterator<Item = GpuPart> {
    let tool = state.inspect.tool;
    let body = (tool != Tool::Hidden).then(|| posed(state)).flatten();
    let layers = body.map_or([None, None], |(tris, classes)| display_parts(tool, state.display.is_wireframe(), &tris, classes));
    layers.into_iter().flatten()
}

fn display_parts(tool: Tool, wire: bool, tris: &[Triangle], classes: Vec<f32>) -> [Option<GpuPart>; 2] {
    // Wireframe needs the original edges and hidden-line depth prepass.
    // Fills have no edges and would still be blended over the wire.
    if tool == Tool::ClearHolder
        && !wire
        && let Some((cut, steel)) = separate_holder(tris, &classes)
    {
        return [Some(cut), Some(steel)];
    }
    let body = match tool {
        Tool::Complete | Tool::ClearHolder => Some(to_part(tris, classes)),
        Tool::Cutting => cutting_part(tris, &classes),
        Tool::Hidden => None,
    };
    [body, None]
}

/// Split a single, already posed body. An incomplete or ambiguous
/// classification keeps the entire model visible as it was supplied.
fn separate_holder(tris: &[Triangle], classes: &[f32]) -> Option<(GpuPart, GpuPart)> {
    use crate::viewport::{CLEAR_HOLDER_CLASS, TOOL_INSERT_CLASS};
    if classes.len() != tris.len() * 3 {
        return None;
    }
    let mut cut = Vec::new();
    let mut steel = Vec::new();
    for (t, &c) in tris.iter().zip(classes.as_chunks::<3>().0) {
        if c == [TOOL_INSERT_CLASS; 3] {
            cut.push(*t);
        } else if c == [TOOL_HOLDER_CLASS; 3] {
            steel.push(*t);
        } else {
            return None;
        }
    }
    if cut.is_empty() || steel.is_empty() {
        return None;
    }
    let insert = to_part(&cut, vec![TOOL_INSERT_CLASS; cut.len() * 3]);
    let mut holder = to_part(&steel, vec![CLEAR_HOLDER_CLASS; steel.len() * 3]);
    holder.fill = true;
    Some((insert, holder))
}

/// Only render complete facets classified as cutting. The pose, displayed
/// edge coordinates and simulation body are unchanged. An unclassified
/// holder cannot stand in for a missing insert.
fn cutting_part(tris: &[Triangle], classes: &[f32]) -> Option<GpuPart> {
    use crate::viewport::TOOL_INSERT_CLASS;
    if classes.len() != tris.len() * 3 {
        return None;
    }
    let cutting: Vec<_> =
        tris.iter().zip(classes.as_chunks::<3>().0).filter_map(|(t, &c)| (c == [TOOL_INSERT_CLASS; 3]).then_some(*t)).collect();
    (!cutting.is_empty()).then(|| to_part(&cutting, vec![TOOL_INSERT_CLASS; cutting.len() * 3]))
}

#[test]
fn cutting_display_preserves_the_classified_facet_and_rejects_unknowns() {
    use crate::viewport::TOOL_INSERT_CLASS as I;
    let h = TOOL_HOLDER_CLASS;
    let p = |x| Point3::new(x, 1., 2.);
    let t = |x| Triangle { a: p(x), b: p(x + 1.), c: p(x + 2.) };
    let tris = [t(10.), t(20.), t(30.)];
    let out = cutting_part(&tris, &[h, h, h, I, I, I, I, h, I]).unwrap();
    assert_eq!(out.verts, to_part(&tris[1..2], vec![I; 3]).verts);
    assert_eq!(out.classes, [I; 3]);
    assert!(cutting_part(&tris, &[h; 9]).is_none());
    assert!(cutting_part(&tris, &[I; 3]).is_none());
}

#[test]
fn clear_holder_keeps_the_same_posed_faces_and_an_opaque_insert() {
    use crate::viewport::{CLEAR_HOLDER_CLASS as C, TOOL_INSERT_CLASS as I};
    let h = TOOL_HOLDER_CLASS;
    let p = |x| Point3::new(x, 1., 2.);
    let t = |x| Triangle { a: p(x), b: p(x + 1.), c: p(x + 2.) };
    let tris = [t(10.), t(20.), t(30.)];
    let classes = vec![h, h, h, I, I, I, h, h, h];
    let [cut, support] = display_parts(Tool::ClearHolder, false, &tris, classes.clone());
    let (cut, support) = (cut.unwrap(), support.unwrap());
    assert_eq!(cut.verts, to_part(&tris[1..2], vec![]).verts);
    assert_eq!(support.verts, to_part(&[tris[0], tris[2]], vec![]).verts);
    assert_eq!(cut.classes, [I; 3]);
    assert_eq!(support.classes, [C; 6]);
    assert!(!cut.fill && support.fill && !cut.stock && !support.stock);
    for (wire, labels) in [(true, classes), (false, vec![h; 9]), (false, vec![I; 6]), (false, vec![h, h, h, I, I, I, I, h, I])]
    {
        let [body, fill] = display_parts(Tool::ClearHolder, wire, &tris, labels.clone());
        let body = body.unwrap();
        assert_eq!(body.verts, to_part(&tris, vec![]).verts);
        assert_eq!(body.classes, labels);
        assert!(!body.fill && fill.is_none());
    }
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
