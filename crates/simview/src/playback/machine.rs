//! The machine of the 3D playback (#2587): the model that `check` judges
//! on, posed with the spindle nose one tool length over the tip at the
//! playhead (#9060) and drawn as its faces (`solid`) in
//! the stock's frame. It shows the machine; it judges nothing (the
//! `machine model` check does).
//! Provenance: our own mapping over `check::model` (the work position
//! plus the origin is the machine position, NISTIR 6556 G54..G59).

use camcraft_sim::geometry::Point3;
use camcraft_sim::machine_model::{Body, BodyKind, BodySource, MachineModel};

use crate::check::inputs::MachineFile;
use crate::check::model::{Posable, posable};

use super::solid::{Face, Side};

/// The most faces of a machine that the window draws.
pub const MAX_FACES: usize = 100_000;

/// The machine of `--machine`, placed so that the stock stays still: what
/// the window poses at the playhead.
#[derive(Clone, Debug)]
pub struct Rig {
    name: String,
    model: Posable<'static>,
    /// The machine position of the stock frame's origin.
    origin: [f64; 3],
    /// The part that carries the work: the table link of a URDF model, else
    /// the work-side part with the most parents, drawn or not. Its movement
    /// is what the picture undoes, so that the stock stands still.
    carrier: Option<usize>,
    /// The joints at the pose with the spindle nose at the stock's origin.
    at_rest: Vec<(String, f64)>,
    /// The spindle nose (machine frame) of that pose.
    nose: Point3,
}

/// The number of parents of `part`, at most `n`.
fn depth(model: &MachineModel, part: usize, n: usize) -> usize {
    let (mut at, mut d) = (part, 0);
    while let Some(p) = model.part_parent(at).filter(|_| d < n) {
        (at, d) = (p, d + 1);
    }
    d
}

/// Whether a body is drawn: the steel, not the room of the tool.
fn drawn(b: &Body) -> bool {
    b.kind != BodyKind::ToolEnvelope
}

/// The centre of the lowest corners of `bodies`: the nose of a spindle
/// that points down -Z, as on the 3-axis mills that `check` judges.
fn lowest(bodies: &[&Body]) -> Option<Point3> {
    let corners: Vec<Point3> = bodies.iter().flat_map(|b| b.triangles.iter().flat_map(|t| [t.a, t.b, t.c])).collect();
    let z = corners.iter().map(|p| p.z).fold(f64::INFINITY, f64::min);
    let low: Vec<&Point3> = corners.iter().filter(|p| p.z - z <= 1e-6).collect();
    let n = low.len() as f64;
    (n > 0.0 && z.is_finite()).then(|| low.iter().fold(Point3::ZERO, |s, p| Point3::new(s.x + p.x / n, s.y + p.y / n, z)))
}

impl Rig {
    /// The rig of machine `m` with the stock frame at machine position
    /// `origin`, or why there is none.
    ///
    /// # Errors
    /// No machine file, no machine position of the stock's work offset,
    /// no model to pose (the words of the check), no spindle body, a pose
    /// refused at the stock's origin, or more faces than [`MAX_FACES`].
    pub fn new(m: Option<&MachineFile>, origin: Option<[f64; 3]>) -> Result<Self, String> {
        let m = m.ok_or("no machine file is given (--machine)")?;
        let origin = origin.ok_or("the machine position of the stock's work offset is not given (--wcs)")?;
        let model = posable(m)?.into_owned();
        let count: usize = model.model.bodies.iter().filter(|b| drawn(b)).map(|b| b.triangles.len()).sum();
        if count > MAX_FACES {
            return Err(format!("{}: the model has {count} faces, more than the {MAX_FACES} that are drawn", m.name));
        }
        if count == 0 {
            return Err(format!("{}: the model has no body to draw (see the notes of the check)", m.name));
        }
        if model.inverted() {
            return Err(format!("{}: a program axis moves its part against the program (direction -1); the picture would draw the spindle away from the tool", m.name));
        }
        let posed = model.pose(origin)?;
        let head = |b: &Body| model.head.get(b.part).copied().unwrap_or(false);
        // The spindle body of a generated model; the tool link of a URDF one.
        let tool = model.model.tool_part();
        let spindle: Vec<&Body> = posed.iter().filter(|b| b.kind == BodyKind::Spindle || (tool == Some(b.part) && head(b) && drawn(b))).collect();
        let nose = lowest(&spindle).ok_or_else(|| format!("{}: the model has no spindle body: the machine is not placed at the tool", m.name))?;
        // The table link of a URDF model, else the work-side part with the most
        // parents, among all the parts: one with no body still moves what it
        // carries, and to hold still another part would slide the table.
        let parts = model.model.part_ids().count();
        let rank = |part: usize| (model.model.table_part() == Some(part), depth(&model.model, part, parts));
        let carrier = (0..parts).filter(|part| !model.head.get(*part).copied().unwrap_or(true)).max_by_key(|part| (rank(*part), std::cmp::Reverse(*part)));
        let at_rest: Vec<(String, f64)> = model.values(origin).into_iter().map(|(k, v)| (k.to_owned(), v)).collect();
        Ok(Self { name: m.name.clone(), model, origin, carrier, nose, at_rest })
    }

    /// The name of the machine file.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Where the bodies come from: a URDF file or the generated model.
    #[must_use]
    pub fn source(&self) -> BodySource {
        self.model.source
    }

    /// The faces of the machine with the spindle nose at `at`, in the stock's
    /// frame: posed at the machine position `at + origin`, then moved so
    /// that the body that carries the work stands still.
    ///
    /// # Errors
    /// The refusal of the pose, such as a position that is not finite.
    pub fn faces_at(&self, at: Point3) -> Result<Vec<Face>, String> {
        let o = self.origin;
        let bodies = self.model.pose([at.x + o[0], at.y + o[1], at.z + o[2]])?;
        // How far the part that carries the work has moved since the pose with
        // the spindle nose at the stock's origin.
        let moved = match self.carrier {
            Some(part) => {
                let now = self.model.model.part_origin(part, &self.model.values([at.x + o[0], at.y + o[1], at.z + o[2]])).map_err(|e| e.to_owned())?;
                let rest: Vec<(&str, f64)> = self.at_rest.iter().map(|(k, v)| (k.as_str(), *v)).collect();
                let rest = self.model.model.part_origin(part, &rest).map_err(|e| e.to_owned())?;
                Point3::new(now[0] - rest[0], now[1] - rest[1], now[2] - rest[2])
            }
            None => Point3::ZERO,
        };
        let (n, d) = (self.nose, moved);
        let back = |p: Point3| Point3::new(p.x - d.x - n.x, p.y - d.y - n.y, p.z - d.z - n.z);
        let side = |b: &Body| if self.model.head.get(b.part).copied().unwrap_or(false) { Side::Head } else { Side::Work };
        Ok(bodies
            .iter()
            .enumerate()
            .filter(|(_, b)| drawn(b))
            .flat_map(|(i, b)| b.triangles.iter().map(move |t| Face { corners: [back(t.a), back(t.b), back(t.c)], side: side(b), body: i }))
            .collect())
    }
}
