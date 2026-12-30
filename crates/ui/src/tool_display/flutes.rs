//! A stationary view of a fluted cutter inside its swept profile.
//! Provenance: the tool's point, diameter, flute length and catalog helix.
//! Groove depth, land width and angular phase are illustrative. This mesh
//! is never used by stock removal, holder checks or the post.
use std::f64::consts::TAU;
use std::sync::{Arc, Mutex};

use camcraft_app::geometry::{Point3, Triangle};
use camcraft_app::sim_tool_body::JudgedOutline;
use camcraft_app::tools::{Tool, ToolKind};

use crate::viewport::{TOOL_HOLDER_CLASS, TOOL_INSERT_CLASS};

type Mesh = (Vec<Triangle>, Arc<[f32]>);

// The tooth sections repeat in a 32-station ring matching the spindle shank.
// The lip at index zero falls away to a narrow web inside the gullet.
const DRILL: [f64; 16] = [1.0, 0.99, 0.985, 0.98, 0.975, 0.97, 0.94, 0.75, 0.54, 0.39, 0.30, 0.26, 0.26, 0.29, 0.37, 0.55];
const MILL: [f64; 8] = [1.0, 0.985, 0.94, 0.86, 0.72, 0.59, 0.55, 0.62];
const N: usize = 32;
type Ring = [Point3; N];

#[derive(Clone, Copy, PartialEq)]
pub(crate) struct Cutter {
    section: &'static [f64],
    radius: f64,
    point: f64,
    length: f64,
    twist: f64,
    steps: u32,
}

impl Cutter {
    pub(crate) fn of(tool: &Tool) -> Option<Self> {
        let band = super::cutting_band(tool);
        let (section, point) = match (tool.kind, tool.flutes) {
            (ToolKind::Drill, Some(2)) if band > 0.0 => (&DRILL[..], band),
            (ToolKind::EndMill, Some(4)) if tool.corner_r == 0.0 => (&MILL[..], 0.0),
            _ => return None,
        };
        let helix = tool.catalog.helix_deg?;
        let radius = tool.diameter * 0.5;
        let length = tool.flute_len;
        if !(radius.is_finite()
            && radius > 0.0
            && length.is_finite()
            && point >= 0.0
            && point < length
            && (0.0..90.0).contains(&helix))
        {
            return None;
        }
        let twist = helix.to_radians().tan() / radius;
        // Limit the rotation between stations and the mesh budget. An
        // extreme catalog angle falls back to the original swept solid.
        let steps = ((length - point) * twist * N as f64 / TAU).ceil();
        if !steps.is_finite() || steps > 96.0 {
            return None;
        }
        Some(Self { section, radius, point, length, twist, steps: (steps as u32).max(8) })
    }

    fn ring(self, z: f64, depth: f64) -> Ring {
        let phase = (z - self.length) * self.twist;
        std::array::from_fn(|i| {
            let radius = self.radius * (1.0 - (1.0 - self.section[i % self.section.len()]) * depth);
            let a = TAU * i as f64 / N as f64 + phase;
            Point3::new(radius * a.cos(), radius * a.sin(), z)
        })
    }

    fn build(self, outline: &JudgedOutline) -> Option<Mesh> {
        // Only replace a complete, straight-diameter profile. Leave a shortened
        // point, an enclosing stack or a different meridian intact.
        let [(0.0, 0.0), (zp, rp), (zl, rl), ..] = outline.cutter.as_slice() else {
            return None;
        };
        if *zp != self.point
            || *zl != self.length
            || *rl != self.radius
            || (rp - self.radius).abs() > 1e-10
            || outline.holder.iter().any(|band| band.above < self.length)
        {
            return None;
        }
        let _span = crate::frame_cost::span("tool/flute-mesh");
        let mut tail = outline.clone();
        tail.cutter.drain(..2);
        let mut tris = tail.mesh();
        let mut colors = vec![TOOL_HOLDER_CLASS; tris.len() * 3];
        let mut face = |a, b, c, cutting| {
            tris.push(Triangle::new(a, b, c));
            colors.extend_from_slice(&[if cutting { TOOL_INSERT_CLASS } else { TOOL_HOLDER_CLASS }; 3]);
        };
        let mut low = self.ring(self.point, 1.0);
        // The point is relieved where each gullet reaches the cone.
        // The end mill has point height zero and keeps its flat end face.
        for (i, p) in low.iter_mut().enumerate() {
            p.z *= self.section[i % self.section.len()];
        }
        for i in 0..N {
            let lip = i % self.section.len();
            face(Point3::ZERO, low[(i + 1) % N], low[i], lip < self.section.len() * 3 / 8 || lip == self.section.len() - 1);
        }
        // The flute runs out to the unmodified shank ring at exactly the
        // declared flute length. The margins retain the full diameter.
        for k in 1..=self.steps {
            let left = f64::from(self.steps - k) / f64::from(self.steps);
            let z = self.length - left * (self.length - self.point);
            let high = self.ring(z, (left * 8.0).min(1.0));
            for i in 0..N {
                let j = (i + 1) % N;
                let margin = i % self.section.len() < if self.point == 0.0 { 2 } else { 1 };
                // The upper ring has advanced by up to one angular step.
                // Split along the short diagonal, almost parallel to the
                // axis, so flat shading does not suggest serrated flutes.
                face(low[i], low[j], high[i], margin);
                face(low[j], high[j], high[i], margin);
            }
            low = high;
        }
        Some((tris, Arc::from(colors)))
    }
}

pub(crate) fn mesh(tool: &Tool, outline: &JudgedOutline) -> Option<Mesh> {
    Cutter::of(tool)?.build(outline)
}

// An external NC scene owns its mesh. A document looks up the current
// operation's outline as the playhead crosses operations or tools change.
struct Entry {
    cutter: Cutter,
    outline: JudgedOutline,
    mesh: Option<Mesh>,
    last: Option<([f64; 3], [f64; 3], Vec<Triangle>)>,
}

#[derive(Default)]
pub(crate) struct Cache(Mutex<Option<Entry>>);

impl Cache {
    pub(crate) fn posed(&self, cutter: Cutter, outline: JudgedOutline, tip: [f64; 3], axis: [f64; 3]) -> Option<Mesh> {
        let mut held = self.0.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if held.as_ref().is_none_or(|e| e.cutter != cutter || e.outline != outline) {
            *held = Some(Entry { cutter, mesh: cutter.build(&outline), outline, last: None });
        }
        let entry = held.as_mut()?;
        let (tris, colors) = entry.mesh.as_ref()?;
        if let Some((prev_tip, prev_axis, posed)) = &entry.last
            && *prev_tip == tip
            && *prev_axis == axis
        {
            return Some((posed.clone(), Arc::clone(colors)));
        }
        let _span = crate::frame_cost::span("tool/flute-pose");
        let posed = camcraft_app::tool_body_view::posed(tris, tip, axis);
        entry.last = Some((tip, axis, posed.clone()));
        Some((posed, Arc::clone(colors)))
    }
}

#[cfg(test)]
mod tests;
