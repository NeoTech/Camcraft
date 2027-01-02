//! Check an imported/plain fixture's real triangle mesh against the steel of a
//! mod vise jaw (#10399). Its bounding box can exceed its steel (e.g. an L-shaped
//! clamp reaching over a jaw), so clear meshes pass even when AABBs meet, while
//! open or unreadable meshes overlapping the jaw produce a visible hold.
//!
//! Provenance: our own geometry over `fixture_clash::Solid` and the two boxes
//! (body, insert) of `modvise::JawParams`; polygon clipping matches `seat_check_bed`.

use super::super::bed::cut;
use super::super::steel::{Steel, is_plain};
use super::{Finding, Level, NOT_CHECKED, finding};
use crate::accessory::mesh::cuboid;
use crate::fixture_clash::Solid;
use crate::geometry::{Point3, Triangle, transform_inverse_point, transform_point};
use crate::held_stock::{Range, TOL};
use crate::modvise::JawParams;
use crate::schema::Location;

/// Axis-aligned box in a mod vise jaw's local frame.
type JawBox = [Range; 3];

/// The body and insert boxes of `j` in its own frame.
fn jaw_boxes(j: &JawParams) -> [JawBox; 2] {
    let (x, face) = (j.centre_x(), j.face_y());
    let front = face - j.jaw_thickness;
    let rear = front - j.body_length;
    let part = |wide: f64, y0: f64, y1: f64, tall: f64| [(x - 0.5 * wide, x + 0.5 * wide), (y0, y1), (0.0, tall)];
    [part(j.body_width, rear, front, j.body_height), part(j.jaw_width, front, face, j.jaw_height)]
}

fn box_tris(b: &JawBox) -> Vec<Triangle> {
    cuboid(Point3::new(b[0].0, b[1].0, b[2].0), Point3::new(b[0].1, b[1].1, b[2].1))
}

/// Shortest straight move along the jaw's own axes (`±X`, `±Y`, `+Z`) that clears
/// `local_tris` from both boxes of the jaw; `None` if no positive shift is found.
fn exit_distance(local_tris: &[Triangle], boxes: &[JawBox; 2]) -> Option<f64> {
    let tris: Vec<[[f64; 3]; 3]> = local_tris.iter().map(|t| [[t.a.x, t.a.y, t.a.z], [t.b.x, t.b.y, t.b.z], [t.c.x, t.c.y, t.c.z]]).collect();
    let dirs = [(0usize, 1.0_f64), (0, -1.0), (1, 1.0), (1, -1.0), (2, 1.0)];
    let mut best = f64::INFINITY;
    for (axis, sign) in dirs {
        let mut need = 0.0_f64;
        for b in boxes {
            let bound = if sign > 0.0 { b[axis].1 } else { b[axis].0 };
            let mut extreme = if sign > 0.0 { f64::INFINITY } else { f64::NEG_INFINITY };
            for f in &tris {
                let mut poly = f.to_vec();
                for (a, r) in b.iter().enumerate().filter(|(a, _)| *a != axis) {
                    poly = cut(&poly, a, r.0 + TOL, 1.0);
                    poly = cut(&poly, a, r.1 - TOL, -1.0);
                }
                if poly.is_empty() {
                    continue;
                }
                // Only keep the part behind the face we are exiting through.
                let side = if sign > 0.0 { -1.0 } else { 1.0 };
                let cut_at = if sign > 0.0 { bound - TOL } else { bound + TOL };
                poly = cut(&poly, axis, cut_at, side);
                for q in poly {
                    extreme = if sign > 0.0 { extreme.min(q[axis]) } else { extreme.max(q[axis]) };
                }
            }
            if extreme.is_finite() {
                let shift = if sign > 0.0 { b[axis].1 - extreme } else { extreme - b[axis].0 };
                need = need.max(shift);
            }
        }
        if need > TOL {
            best = best.min(need);
        }
    }
    (best.is_finite() && best > TOL).then_some(best)
}

/// Judge every plain (imported/file) fixture in `tagged` against every mod vise jaw.
pub(super) fn judge_plain(tagged: &[Steel], setup: &str, from: &str, can_meet: impl Fn(&Steel, &Steel) -> bool, out: &mut Vec<Finding>) {
    let to_local = |p: Point3, from_at: &Location, to_at: &Location| transform_inverse_point(transform_point(p, from_at.pos, from_at.rot), to_at.pos, to_at.rot);
    for b in tagged.iter().filter(|s| is_plain(&s.def)) {
        for o in tagged {
            let Some(jaw) = &o.def.mod_jaw else { continue };
            if !can_meet(b, o) {
                continue;
            }
            if o.reshaped {
                let what = format!("it stands at the mod vise jaw '{}', and '{}' has an imported shape: nothing checked if the two are in each other", o.name, o.name);
                out.push(finding(&b.name, setup, from, Level::Unchecked, NOT_CHECKED, what));
                continue;
            }
            let Some(facets) = b.facets.as_deref().filter(|f| !f.is_empty()) else {
                let what = format!("it stands at the mod vise jaw '{}', and its shape cannot be read (empty mesh), so nothing checked if the two are in each other: move it clear of the jaw", o.name);
                out.push(finding(&b.name, setup, from, Level::Hold, "fixture_in_a_jaw", what));
                continue;
            };
            let local: Vec<Triangle> = facets.iter().map(|t| Triangle::new(to_local(t.a, &b.at, &o.at), to_local(t.b, &b.at, &o.at), to_local(t.c, &b.at, &o.at))).collect();
            let boxes = jaw_boxes(jaw);
            let (body_tris, insert_tris) = (box_tris(&boxes[0]), box_tris(&boxes[1]));
            let (fixture, body, insert) = (Solid::new(&local), Solid::new(&body_tris), Solid::new(&insert_tris));
            if fixture.unread(&body, TOL) || fixture.unread(&insert, TOL) {
                let what = format!("it stands at the mod vise jaw '{}', and its shape cannot be read as a closed solid, so nothing checked if the two are in each other: move it clear of the jaw", o.name);
                out.push(finding(&b.name, setup, from, Level::Hold, "fixture_in_a_jaw", what));
                continue;
            }
            if fixture.clash(&body, TOL).is_some() || fixture.clash(&insert, TOL).is_some() {
                let what = match exit_distance(&local, &boxes) {
                    Some(deep) => format!("it stands {deep:.3} mm in the mod vise jaw '{}'. On the machine it cannot stand there: move it clear of the jaw", o.name),
                    None => format!("it stands in the mod vise jaw '{}'. On the machine it cannot stand there: move it clear of the jaw", o.name),
                };
                out.push(finding(&b.name, setup, from, Level::Hold, "fixture_in_a_jaw", what));
            }
        }
    }
}
