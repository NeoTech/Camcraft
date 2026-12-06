//! #5747: the opening traverse from the tool-change position against each
//! "Do not touch" item - the #2901 premise (the control does not know its
//! X/Y after a tool change, so the post sends Z and then X/Y on one plane
//! that can cross any point of the setup) applied to the protected items.
//! Provenance: our own reading of the shop rule "never traverse through
//! what must not be touched"; no vendor material consulted.
//!
//! The opening rapid of a cached path starts over its own entry
//! (`Toolpath::seat_approach`), so no move of the path holds the traverse
//! and the move-by-move check (`AvoidSpec::hits_named`) cannot see it. No
//! line of that traverse is known, so this law judges the plane: the
//! path's start height, read along the first move's tool axis, must stand
//! at or over each item's top plus the required standoff. The tool tip is
//! the lowest point of a milling tool along its axis, so the shank and the
//! holder stand higher still and add nothing to the verdict.

use super::avoid::AvoidSpec;
use crate::cl::{Toolpath, normalize_axis};

/// One protected item that stands above the opening traverse plane.
#[derive(Clone, Debug, PartialEq)]
pub struct ApproachLow {
    /// The item's label (`AvoidItem::label`).
    pub label: String,
    /// The plane the opening traverse runs on, mm along the tool axis.
    pub height_mm: f64,
    /// The item's highest point, mm along the same axis.
    pub top_mm: f64,
    /// The height the plane must reach: `top_mm` plus the spec's standoff.
    pub need_mm: f64,
    /// Whether the first move's tool axis is not upright: then the
    /// heights are measured along that axis, not along Z.
    pub tilted: bool,
}

/// Every item of `spec` whose top plus `spec.clearance` stands more than
/// `tol` over the plane of `path`'s opening traverse, in item order.
/// Empty for an empty path or spec. `Err` names a non-finite start, axis,
/// standoff or item point: the law cannot judge it, so the caller refuses.
pub fn avoid_approach_low(path: &Toolpath, spec: &AvoidSpec, tol: f64) -> Result<Vec<ApproachLow>, String> {
    let Some(first) = path.moves.first() else {
        return Ok(Vec::new());
    };
    if spec.items.is_empty() {
        return Ok(Vec::new());
    }
    let axis = match first.axis {
        Some(a) => normalize_axis(a).ok_or_else(|| "the first move's tool axis is not a finite direction".to_owned())?,
        None => [0.0, 0.0, 1.0],
    };
    let along = |p: [f64; 3]| p[0] * axis[0] + p[1] * axis[1] + p[2] * axis[2];
    let height = along([first.from.x, first.from.y, first.from.z]);
    if !height.is_finite() || !spec.clearance.is_finite() || spec.clearance < 0.0 {
        return Err("the opening traverse height or the 'Do not touch' clearance is not finite".to_owned());
    }
    let tilted = (axis[2] - 1.0).abs() > 1e-9;
    let mut out = Vec::new();
    for item in &spec.items {
        let pts = item.tris.iter().flat_map(|t| [t.a, t.b, t.c]).map(|p| [p.x, p.y, p.z]).chain(item.edges.iter().flat_map(|(a, b)| [*a, *b]));
        let mut top = f64::NEG_INFINITY;
        for p in pts {
            let h = along(p);
            if !h.is_finite() {
                return Err(format!("protected item '{}' has non-finite geometry", item.label));
            }
            top = top.max(h);
        }
        if !top.is_finite() {
            continue;
        }
        let need = top + spec.clearance;
        if need > height + tol {
            out.push(ApproachLow { label: item.label.clone(), height_mm: height, top_mm: top, need_mm: need, tilted });
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cl::{Move, MoveKind};
    use crate::geometry::{Point3, Triangle};
    use crate::verify::{AvoidItem, Cutter};

    fn spec(top: f64, clearance: f64) -> AvoidSpec {
        let t = Triangle::new(Point3::new(-6.0, -6.0, top), Point3::new(6.0, -6.0, top), Point3::new(6.0, 6.0, top));
        let cutter = Cutter {
            radius: 3.0,
            corner_r: 0.0,
            tip_angle: 0.0,
            flute_len: 15.0,
            shank_radius: 6.0,
            shank_len: 12.0,
            holder_radius: 14.0,
            holder_len: 20.0,
            body: None,
            neck: None,
            undercut: None,
        };
        AvoidSpec { items: vec![AvoidItem { label: "tower face #1".into(), tris: vec![t], edges: vec![] }], cutter, clearance }
    }

    fn opening(z: f64, axis: Option<[f64; 3]>) -> Toolpath {
        let mut m = Move::new(MoveKind::Rapid, Point3::new(40.0, 40.0, z), Point3::new(40.0, 40.0, 20.0), None);
        m.axis = axis;
        Toolpath::new(vec![m])
    }

    #[test]
    fn an_item_over_the_traverse_plane_is_named() {
        let low = avoid_approach_low(&opening(26.0, None), &spec(24.0, 5.0), 1e-4).expect("judged");
        assert_eq!(low.len(), 1);
        assert_eq!(low[0].label, "tower face #1");
        assert!((low[0].need_mm - 29.0).abs() < 1e-9 && (low[0].height_mm - 26.0).abs() < 1e-9 && !low[0].tilted);
    }

    #[test]
    fn a_plane_over_the_item_and_its_standoff_is_clear() {
        assert!(avoid_approach_low(&opening(29.0, None), &spec(24.0, 5.0), 1e-4).expect("judged").is_empty());
        assert!(avoid_approach_low(&opening(35.0, Some([0.0, 0.0, 1.0])), &spec(24.0, 5.0), 1e-4).expect("judged").is_empty());
        assert!(avoid_approach_low(&Toolpath::new(vec![]), &spec(24.0, 5.0), 1e-4).expect("judged").is_empty());
    }

    #[test]
    fn a_tilted_axis_reads_heights_along_the_axis() {
        // Axis +X: the start at X 40 stands 40 along it; the item reaches X 6 (+5 = 11).
        let low = avoid_approach_low(&opening(26.0, Some([1.0, 0.0, 0.0])), &spec(24.0, 5.0), 1e-4).expect("judged");
        assert!(low.is_empty());
        let low = avoid_approach_low(&opening(26.0, Some([0.0, 1.0, 1.0])), &spec(80.0, 5.0), 1e-4).expect("judged");
        assert_eq!(low.len(), 1);
        assert!(low[0].tilted);
    }

    #[test]
    fn a_non_finite_start_is_refused_not_passed() {
        assert!(avoid_approach_low(&opening(f64::NAN, None), &spec(24.0, 5.0), 1e-4).is_err());
    }
}
