//! #2221: the external program's world paths and mapped tools in the native viewport.
//! Provenance: CamCraft's NC frames, CL renderer, installed holder stacks and lathe body axes.

use std::collections::BTreeMap;
use std::ops::Range;
use std::sync::{Arc, Mutex};

use camcraft_app::cl::MoveKind;
use camcraft_app::geometry::{Point3, Triangle};
use camcraft_app::nc_sim::{NcTool, playback::Playback};
use camcraft_app::schema::{ToolBody, Toolpath};
use camcraft_app::sim::Frame;
use camcraft_app::sim_lathe_body::{self, LatheAxes};
use camcraft_app::sim_tool_body::JudgedOutline;
use camcraft_app::tool_body::{self, BodyFrame};
use camcraft_app::{model, tool_body_view, tools::ToolKind};

use super::Setup;
use crate::egui_app::{colorvision, theme};
use crate::overlay_parts::Overlay;
use crate::path_lines::{PathDraw, cache_lines};
use crate::path_overlay::{KEY_ORDER, PathOverlay, move_kinds};
use crate::play_inspect::Paths;
use crate::state::State;
use crate::tool_display::{flutes, lathe_classes, spindle_classes};

type Vertices = Arc<Vec<[f32; 6]>>;
type PosedMesh = (Vec<Triangle>, Arc<[f32]>);

struct Drawing {
    shown: Range<usize>,
    palette: colorvision::Semantic,
    ground: egui::Color32,
    arm: f64,
    lines: Vertices,
    arrows: Vertices,
}

enum Mesh {
    Spindle { tris: Vec<Triangle>, classes: Arc<[f32]>, top: f64 },
    Lathe { tris: Arc<[Triangle]>, classes: Arc<[f32]> },
}

#[derive(Clone, Copy, PartialEq)]
struct Pose {
    op: usize,
    tip: [f64; 3],
    axis: [f64; 3],
}

struct Mount {
    station: u32,
    path: usize,
    sign: [f64; 3],
    shift: [f64; 3],
}

impl Mount {
    fn centre(&self, point: [f64; 3]) -> [f64; 3] {
        std::array::from_fn(|i| point[i] + self.shift[i])
    }
}

/// The source, work frames and T bindings are frozen for the life of this
/// scene. Replacing a run retires the complete cache even on the same tab.
pub(crate) struct Scene {
    pub visible: bool,
    /// Offered only when an insert outline remains after hiding a body.
    pub insert_bodies: Option<bool>,
    paths: Vec<(Toolpath, [bool; 3])>,
    kinds: [bool; 3],
    drawing: Mutex<Option<Drawing>>,
    tools: BTreeMap<u32, Mesh>,
    operations: Vec<Mount>,
    noses: BTreeMap<u32, Vec<(Point3, Point3)>>,
    last: Mutex<Option<(Pose, PosedMesh)>>,
}

impl Scene {
    pub(crate) fn new(state: &State, setup: &Setup, run: &Playback) -> Self {
        let _span = crate::frame_cost::span("nc/scene");
        // External findings name NC lines, sometimes with many generated
        // moves. Keep those in Issues rather than inventing a CL move index.
        let mut kinds = [false; 3];
        let paths = run.paths.iter()
            .map(|p| {
                let path = Toolpath::new(p.clone(), Vec::new());
                let seen = move_kinds(&path);
                for (any, present) in kinds.iter_mut().zip(seen) {
                    *any |= present;
                }
                (path, seen)
            })
            .collect();
        let mut tools = BTreeMap::new();
        for tool in &run.tools.tools {
            match mesh(state, setup, tool) {
                Ok(Some(body)) => {
                    tools.insert(tool.number, body);
                }
                Ok(None) => {}
                Err(reason) => diag_warn!("NC display: T{} '{}': {reason}", tool.number, tool.name),
            }
        }
        let operations = run
            .stations
            .iter()
            .zip(&run.frames)
            .zip(&run.cutter_shifts)
            .zip(&run.path_indices)
            .map(|(((&station, frame), &shift), &path)| Mount { station, path, sign: frame.sign, shift })
            .collect();
        let mut noses = BTreeMap::new();
        if setup.inputs.dialect.ends_with("-lathe") {
            for tool in &run.tools.tools {
                let radius = tool.tool.nose_radius;
                if matches!(tool.tool.kind, ToolKind::Turning | ToolKind::Bore) && radius > 0.0 {
                    let outline = match setup.opts.bore_edges.get(&tool.number) {
                        Some(edge) => match edge.profile(&tool.tool).and_then(edge_outline) {
                            Ok(lines) => lines,
                            Err(why) => {
                                diag_warn!("NC display: T{} edge unavailable: {why}", tool.number);
                                continue;
                            }
                        },
                        None => nose_circle(radius),
                    };
                    noses.insert(tool.number, outline);
                }
            }
        }
        let insert_bodies = noses.keys().any(|n| matches!(tools.get(n), Some(Mesh::Lathe { .. }))).then_some(true);
        Self {
            // A dense stack of passes can completely cover a turning insert.
            // Keep the live block and nose showing. Paths restores the full program.
            visible: !setup.inputs.dialect.ends_with("-lathe"),
            insert_bodies,
            paths,
            kinds,
            tools,
            operations,
            noses,
            drawing: Mutex::default(),
            last: Mutex::default(),
        }
    }

    /// Height used by Show Machine, including a temporary library tool.
    pub(crate) fn spindle_height(&self, op: usize) -> Option<f64> {
        let mount = self.operations.get(op)?;
        match self.tools.get(&mount.station)? {
            Mesh::Spindle { top, .. } => Some(*top),
            Mesh::Lathe { .. } => None,
        }
    }

    /// The operation and its pilot share one source path. Tool numbers
    /// may repeat, so neither the station nor the op index identifies it.
    fn shown(&self, state: &State) -> Option<Range<usize>> {
        if !self.visible {
            return None;
        }
        match state.inspect.paths {
            Paths::Normal => Some(0..self.paths.len()),
            Paths::Hidden | Paths::Move => None,
            Paths::Current => {
                let op = state.nc.play.as_ref()?.script.at(state.sim.as_ref()?.t).op?;
                let path = self.operations.get(op)?.path;
                (path < self.paths.len()).then(|| path..path + 1)
            }
        }
    }

    pub(crate) fn kinds(&self, state: &State) -> Vec<MoveKind> {
        if crate::play_inspect::active::selected(state) {
            return crate::play_inspect::active::kinds(state);
        }
        let Some(shown) = self.shown(state) else { return Vec::new() };
        let kinds = if shown.len() == 1 { self.paths[shown.start].1 } else { self.kinds };
        KEY_ORDER.into_iter().zip(kinds).filter_map(|(kind, has)| has.then_some(kind)).collect()
    }

    /// Keep CamCraft's normal arc chords, dashed rapids, direction arrows,
    /// ceilings and palette. Only the source of the CL paths changes.
    pub(crate) fn overlay(&self, state: &State) -> PathOverlay {
        if crate::play_inspect::active::selected(state) {
            return crate::play_inspect::active::overlay(state);
        }
        let Some(shown) = self.shown(state) else { return PathOverlay::default() };
        let palette = *colorvision::palette_of(&state.session_prefs);
        let ground = theme::current().viewport;
        let arm = state.frame_cache.paths.arm(&state.world);
        let mut cached = self.drawing.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if cached.as_ref().is_none_or(|d| d.shown != shown || d.palette != palette || d.ground != ground || d.arm != arm) {
            let _span = crate::frame_cost::span("nc/scene.paths");
            let mut draw = PathDraw::default();
            for (path, _) in &self.paths[shown.clone()] {
                if !cache_lines(&mut draw, path, &palette, 1.0, arm) {
                    break;
                }
            }
            *cached = Some(Drawing { shown, palette, ground, arm, lines: Arc::new(draw.lines), arrows: Arc::new(draw.arrows) });
        }
        let mut out = PathOverlay::default();
        if let Some(d) = cached.as_ref() {
            out.lines.share(&d.lines, d.lines.len());
            out.arrows.share(&d.arrows, d.arrows.len());
        }
        out
    }

    /// Preserve the normal grid, WCS and machine without painting a selected
    /// document operation's unrelated regions, height planes and warnings.
    pub(crate) fn with_grid(&self, state: &State, arrows: &mut Overlay, marks: &mut Overlay) -> Overlay {
        let mut out = Overlay::default();
        out.own(crate::interact::ground_grid_lines(state));
        out.own(crate::overlay_parts::furniture_lines(state));
        let paths = self.overlay(state);
        out.append(paths.lines);
        *arrows = paths.arrows;
        *marks = paths.marks;
        out.own(crate::work_envelope::overlay_lines(state));
        out.own(crate::machine_view::overlay_lines(state));
        out.capped()
    }

    /// Show the active edge even without a holder model. The outline
    /// and a fitted body share the nose centre and signed work axes.
    pub(crate) fn nose(&self, frame: Frame, mut draw: impl FnMut([f64; 3], [f64; 3])) {
        let Some(m) = frame.op.and_then(|i| self.operations.get(i)) else {
            return;
        };
        let Some(chords) = self.noses.get(&m.station) else {
            return;
        };
        let [x, y, z] = m.centre([frame.pos.x, frame.pos.y, frame.pos.z]);
        let world = |p: &Point3| [x + m.sign[0] * p.x, y, z + m.sign[2] * p.z];
        for (a, b) in chords {
            draw(world(a), world(b));
        }
    }

    /// A lathe body is fitted at the CL datum (set_lathe_tool_body).
    /// The script and the cursor continue to follow the control point.
    #[cfg(test)]
    pub(crate) fn posed(&self, frame: Frame) -> Option<Vec<Triangle>> {
        self.posed_part(frame).map(|(tris, _)| tris)
    }

    /// Posed triangles paired with their per-vertex holder/insert shading classes.
    pub(crate) fn posed_part(&self, frame: Frame) -> Option<PosedMesh> {
        let key = Pose { op: frame.op?, tip: [frame.pos.x, frame.pos.y, frame.pos.z], axis: frame.axis };
        let mount = self.operations.get(key.op)?;
        let body = self.tools.get(&mount.station)?;
        if self.insert_bodies == Some(false) && matches!(body, Mesh::Lathe { .. }) && self.noses.contains_key(&mount.station) {
            return None;
        }
        let mut last = self.last.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some((old, (triangles, classes))) = last.as_ref()
            && *old == key
        {
            return Some((triangles.clone(), Arc::clone(classes)));
        }
        let _span = crate::frame_cost::span("nc/scene.pose");
        let (triangles, classes) = match body {
            Mesh::Spindle { tris, classes, .. } => (tool_body_view::posed(tris, key.tip, key.axis), Arc::clone(classes)),
            Mesh::Lathe { tris, classes } => {
                let sign = mount.sign;
                let axes = LatheAxes::new([sign[0], 0.0, 0.0], [0.0, 0.0, sign[2]])?;
                (sim_lathe_body::posed(tris, mount.centre(key.tip), &axes), Arc::clone(classes))
            }
        };
        *last = Some((key, (triangles.clone(), Arc::clone(&classes))));
        Some((triangles, classes))
    }
}

fn edge_outline(profile: camcraft_app::stock_sim::LatheProfile) -> Result<Vec<(Point3, Point3)>, String> {
    use std::f64::consts::{FRAC_PI_2, PI};
    // At rest the field's convex hull is the segment joining the end
    // centres. Draw its two outward semicircles and common tangents.
    let (hull, radius) = profile.swept_outline(0.0, 0.0, 0.0, 0.0).map_err(|e| e.to_string())?;
    let [a, b] = hull.as_slice() else {
        return Err("expected two boring edge centres".into());
    };
    let direction = (b[1] - a[1]).atan2(b[0] - a[0]);
    let mut lines = Vec::new();
    for (centre, other, start) in [(a, b, direction + FRAC_PI_2), (b, a, direction - FRAC_PI_2)] {
        let at = |p: &[f64; 2], t: f64| Point3::new(p[0] + radius * t.cos(), 0.0, p[1] + radius * t.sin());
        let mut last = at(centre, start);
        lines.push((at(other, start), last));
        for i in 1..=24 {
            let next = at(centre, start + PI * f64::from(i) / 24.0);
            lines.push((last, next));
            last = next;
        }
    }
    Ok(lines)
}

fn nose_circle(radius: f64) -> Vec<(Point3, Point3)> {
    use camcraft_app::{
        cl::{ArcPlane, Move},
        geo2d::Point2,
    };
    let p = Point3::new(radius, 0.0, 0.0);
    let q = Point3::new(-radius, 0.0, 0.0);
    // As in the G-code reader, two halves distinguish a full circle
    // from an arc of zero sweep.
    [(p, q), (q, p)]
        .into_iter()
        .flat_map(|(from, to)| {
            let half = Move::new(MoveKind::Feed, from, to, None).with_arc_in(Point2::new(0.0, 0.0), true, ArcPlane::Xz);
            crate::interact::arc_segments(&half)
        })
        .collect()
}

fn body_of(state: &State, setup: &Setup, tool: &NcTool) -> Option<ToolBody> {
    // The resolver gives library rows private names. A catalog or library
    // tool with no body must never borrow one from a document tool.
    if let Some(row) = setup.opts.library.iter().find(|r| r.name == tool.name) {
        return row.body.clone();
    }
    let entity = model::find_by_name(&state.world, &tool.name)?;
    tool_body::body_of(&state.world, &entity)
}

fn mesh(state: &State, setup: &Setup, tool: &NcTool) -> Result<Option<Mesh>, String> {
    let body = body_of(state, setup, tool);
    let turning = setup.inputs.dialect.ends_with("-lathe");
    if let Some(b) = &body
        && let BodyFrame::Lathe { zone, .. } = &b.frame
    {
        if !turning {
            return Err("lathe body without a lathe frame, showing the tip only".into());
        }
        let classes = lathe_classes(&b.facets, zone.map(|z| (z.lo, z.hi)));
        return Ok(Some(Mesh::Lathe { tris: Arc::clone(&b.facets), classes }));
    }
    // Bore serves both machines. A turning insert with no fitted body
    // keeps CamCraft's tip marker, never a made-up, revolved holder.
    if tool_body::LATHE_HELD.contains(&tool.tool.kind) || (turning && tool.tool.kind == ToolKind::Bore) {
        return Ok(None);
    }
    let stack = tool.installed.stack(&tool.tool);
    let mut outline = JudgedOutline::new(&tool.installed.judged, &stack).map_err(|e| e.to_string())?;
    if let Some(profile) = body.filter(|b| !b.machine_default).and_then(|b| b.spun) {
        let stored = JudgedOutline::new(&tool.tool, &stack).map_err(|e| e.to_string())?;
        outline = outline.with_drawn(profile.outline(), stored.cutter).map_err(|e| e.to_string())?;
    }
    let (tris, classes) = if let Some(mesh) = flutes::mesh(&tool.tool, &outline) {
        mesh
    } else {
        let tris = outline.mesh();
        let classes = spindle_classes(&tris, &tool.installed.judged);
        (tris, classes)
    };
    Ok(Some(Mesh::Spindle { top: outline.top(), tris, classes }))
}

#[cfg(test)]
mod tests;
