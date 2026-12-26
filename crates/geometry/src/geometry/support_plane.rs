//! A rigidly placed mesh's lower horizontal support face (#4725).
//!
//! Provenance: standard planar-region and rigid-transform geometry; the
//! safety limits follow this repository's 3-2-1 placement tolerances.

use thiserror::Error;

use super::feature::{FaceKind, Features};
use super::{Point3, Triangle, normalize_quat, quat_rotate_point, transform_point};

/// The allowed sine of a support face's tilt.
///
/// This is the same strict scale as fixture placement, not the one-degree
/// snapping limit used to choose a WCS origin.
pub const SUPPORT_NORMAL_TOL: f64 = 1e-4;

/// The allowed distance, in mm, from the lower support plane to the mesh's
/// lowest posed vertex and across that support face.
pub const SUPPORT_PLANE_TOL_MM: f64 = 1e-4;

/// A member's solved setup-frame translation to Z=0.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ZPlaneSupport {
    /// The lowest posed vertex Z before the translation, in mm.
    pub lower_z: f64,
    /// The setup-frame Z translation that places that support at Z=0.
    pub z_delta: f64,
    /// Stable local feature id of the supporting face.
    pub face_id: u64,
}

/// Why one mesh cannot be aligned by translation alone.
#[derive(Clone, Copy, Debug, Error, PartialEq, Eq)]
pub enum SupportPlaneError {
    #[error("the model carries no geometry")]
    MissingGeometry,
    #[error("the model's placement is not a finite rigid pose")]
    InvalidPose,
    #[error("the model carries non-finite geometry")]
    NonFiniteGeometry,
    #[error("the feature topology no longer matches the model geometry")]
    InvalidTopology,
    #[error("the model's lowest geometry has no strictly horizontal planar support face")]
    NoLowerSupport,
}

/// Solve one translation-only landing in a rigid target frame.
///
/// `facets` and `features` stay in the model's local frame. `position`
/// and `rotation` pose that frame in the setup. A face qualifies only
/// when it is planar, positive-area, strictly horizontal, as flat as the
/// placement tolerance and at the mesh's lowest posed Z within that same
/// distance tolerance. No part is moved here.
pub fn solve_z_plane_support(
    facets: &[Triangle],
    features: &Features,
    position: Point3,
    rotation: [f64; 4],
) -> Result<ZPlaneSupport, SupportPlaneError> {
    if facets.is_empty() {
        return Err(SupportPlaneError::MissingGeometry);
    }
    let Some(rotation) = normalize_quat(rotation) else {
        return Err(SupportPlaneError::InvalidPose);
    };
    if !position.is_finite() {
        return Err(SupportPlaneError::InvalidPose);
    }

    let mut lower_z = f64::INFINITY;
    for triangle in facets {
        for point in [triangle.a, triangle.b, triangle.c] {
            if !point.is_finite() {
                return Err(SupportPlaneError::NonFiniteGeometry);
            }
            let posed = transform_point(point, position, rotation);
            if !posed.is_finite() {
                return Err(SupportPlaneError::NonFiniteGeometry);
            }
            lower_z = lower_z.min(posed.z);
        }
    }
    if !lower_z.is_finite() {
        return Err(SupportPlaneError::MissingGeometry);
    }

    for face in &features.faces {
        if face.kind != FaceKind::Planar || !face.area.is_finite() || face.area <= 0.0 {
            continue;
        }
        let normal = quat_rotate_point(
            rotation,
            Point3::new(face.normal[0], face.normal[1], face.normal[2]),
        );
        let normal_len = normal.dot(normal).sqrt();
        let lean = normal.x.hypot(normal.y);
        if !normal_len.is_finite()
            || normal_len <= 0.0
            || !lean.is_finite()
            || lean > SUPPORT_NORMAL_TOL * normal_len
        {
            continue;
        }

        let Some((face_min, face_max)) = face_z_range(facets, &face.facets, position, rotation)?
        else {
            continue;
        };
        if face_max - face_min > SUPPORT_PLANE_TOL_MM {
            continue;
        }
        if (face_min - lower_z).abs() > SUPPORT_PLANE_TOL_MM {
            continue;
        }
        if belongs_to_curved_patch(features, face)? {
            continue;
        }
        let z_delta = -lower_z;
        if !z_delta.is_finite() {
            return Err(SupportPlaneError::InvalidPose);
        }
        return Ok(ZPlaneSupport {
            lower_z,
            z_delta,
            face_id: face.id,
        });
    }
    Err(SupportPlaneError::NoLowerSupport)
}

/// Is `face` a strip of a faceted curved wall? None of those strips is a
/// physical support plane. The smooth patch alone does not say it: a flat
/// bottom is in one patch with its rounded edges. Thus the flat-face rule
/// of [`super::feature::weld_keys`] decides, as it does for a click (#5890).
fn belongs_to_curved_patch(
    features: &Features,
    face: &super::feature::Face,
) -> Result<bool, SupportPlaneError> {
    let Some(first) = face.facets.first() else {
        return Ok(false);
    };
    let patch = *features
        .facet_patch
        .get(*first as usize)
        .ok_or(SupportPlaneError::InvalidTopology)?;
    for index in &face.facets {
        if features.facet_patch.get(*index as usize) != Some(&patch) {
            return Err(SupportPlaneError::InvalidTopology);
        }
    }
    let keys = super::feature::weld_keys(features);
    let key = features
        .facet_face
        .get(*first as usize)
        .and_then(|at| keys.get(*at as usize))
        .ok_or(SupportPlaneError::InvalidTopology)?;
    Ok(keys.iter().filter(|other| *other == key).count() > 1)
}

fn face_z_range(
    facets: &[Triangle],
    indices: &[u32],
    position: Point3,
    rotation: [f64; 4],
) -> Result<Option<(f64, f64)>, SupportPlaneError> {
    let mut low = f64::INFINITY;
    let mut high = f64::NEG_INFINITY;
    for index in indices {
        let triangle = facets
            .get(*index as usize)
            .ok_or(SupportPlaneError::InvalidTopology)?;
        for point in [triangle.a, triangle.b, triangle.c] {
            let z = transform_point(point, position, rotation).z;
            if !z.is_finite() {
                return Err(SupportPlaneError::NonFiniteGeometry);
            }
            low = low.min(z);
            high = high.max(z);
        }
    }
    Ok(
        (indices.iter().next().is_some() && low.is_finite() && high.is_finite())
            .then_some((low, high)),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::{Mesh, cube, cylinder, feature, quat_from_axis_angle, quat_mul};

    /// A 40 x 40 x 10 plate whose two long bottom edges are rounded with
    /// radius `r`, `chords` strips each.
    fn rounded_plate(r: f64, chords: u32) -> Mesh {
        let arc = |k: u32| (std::f64::consts::FRAC_PI_2 * f64::from(k) / f64::from(chords)).sin_cos();
        let mut p = vec![[40.0, 10.0], [0.0, 10.0]];
        p.extend((0..=chords).map(|k| {
            let (s, c) = arc(k);
            [r - r * c, r - r * s]
        }));
        p.extend((0..=chords).map(|k| {
            let (s, c) = arc(k);
            [40.0 - r + r * s, r - r * c]
        }));
        let n = p.len();
        let v = |i: usize, y: f64| Point3::new(p[i % n][0], y, p[i % n][1]);
        let mut facets = Vec::new();
        for i in 0..n {
            facets.push(Triangle::new(v(i, 0.0), v(i, 40.0), v(i + 1, 40.0)));
            facets.push(Triangle::new(v(i, 0.0), v(i + 1, 40.0), v(i + 1, 0.0)));
        }
        for k in 1..n - 1 {
            facets.push(Triangle::new(v(0, 0.0), v(k, 0.0), v(k + 1, 0.0)));
            facets.push(Triangle::new(v(0, 40.0), v(k + 1, 40.0), v(k, 40.0)));
        }
        Mesh::from_facets(facets)
    }

    fn block() -> Mesh {
        cube(Point3::new(-10.0, -5.0, 0.0), Point3::new(10.0, 5.0, 8.0))
    }

    fn solve(
        mesh: &Mesh,
        position: Point3,
        rotation: [f64; 4],
    ) -> Result<ZPlaneSupport, SupportPlaneError> {
        solve_z_plane_support(
            &mesh.facets,
            &feature::features_of_facets(&mesh.facets),
            position,
            rotation,
        )
    }

    #[test]
    fn a_flat_lower_face_solves_one_setup_z_translation() {
        let mesh = block();
        let got = solve(&mesh, Point3::new(4.0, -3.0, 7.0), [0.0, 0.0, 0.0, 1.0])
            .expect("flat lower face");
        assert_eq!(got.lower_z, 7.0);
        assert_eq!(got.z_delta, -7.0);
    }

    #[test]
    fn the_wcs_snap_angle_is_too_loose_for_support_safety() {
        let mesh = block();
        let half_degree = 0.5_f64.to_radians();
        let rotation = quat_from_axis_angle(0, half_degree);
        let error = solve(&mesh, Point3::ZERO, rotation).expect_err("tilted support");
        assert_eq!(error, SupportPlaneError::NoLowerSupport);
    }

    #[test]
    fn an_elevated_face_does_not_hide_lower_tilted_geometry() {
        let mut facets = block().facets.to_vec();
        facets.push(Triangle::new(
            Point3::new(1.0, 1.0, -1.0),
            Point3::new(2.0, 1.0, 0.0),
            Point3::new(1.0, 2.0, 0.0),
        ));
        let mesh = Mesh::from_facets(facets);
        let error =
            solve(&mesh, Point3::ZERO, [0.0, 0.0, 0.0, 1.0]).expect_err("lower tilted triangle");
        assert_eq!(error, SupportPlaneError::NoLowerSupport);
    }

    #[test]
    fn a_curved_strip_at_the_lowest_z_is_not_a_support_face() {
        let mesh = cylinder(20.0, 8.0, 32);
        // Half a segment of roll puts one strip, not one line, at the bottom.
        let roll = quat_from_axis_angle(2, std::f64::consts::PI / 32.0);
        let rotation = quat_mul(quat_from_axis_angle(1, std::f64::consts::FRAC_PI_2), roll);
        let lowest = |p: Point3| transform_point(p, Point3::ZERO, rotation).z;
        let bottom = -10.0 * (std::f64::consts::PI / 32.0).cos();
        let flat = mesh.facets.iter().filter(|t| {
            [t.a, t.b, t.c].into_iter().all(|p| (lowest(p) - bottom).abs() < 1e-9)
        });
        assert_eq!(flat.count(), 2, "one whole strip lies at the lowest Z");
        let error = solve(&mesh, Point3::ZERO, rotation).expect_err("curved cylinder side");
        assert_eq!(error, SupportPlaneError::NoLowerSupport);
    }

    #[test]
    fn a_flat_bottom_with_rounded_edges_is_a_support_face() {
        for r in [0.5, 1.0, 3.0] {
            for chords in [2, 6, 12] {
                let mesh = rounded_plate(r, chords);
                let got = solve(&mesh, Point3::new(0.0, 0.0, 7.0), [0.0, 0.0, 0.0, 1.0])
                    .unwrap_or_else(|e| panic!("r {r}, {chords} chords: {e}"));
                assert!((got.z_delta + 7.0).abs() < 1e-9, "r {r}, {chords} chords: {got:?}");
            }
        }
    }

    #[test]
    fn missing_or_bad_geometry_refuses_by_reason() {
        let features = Features::default();
        assert_eq!(
            solve_z_plane_support(&[], &features, Point3::ZERO, [0.0, 0.0, 0.0, 1.0]),
            Err(SupportPlaneError::MissingGeometry)
        );
        let bad = Triangle::new(
            Point3::new(f64::NAN, 0.0, 0.0),
            Point3::new(1.0, 0.0, 0.0),
            Point3::new(0.0, 1.0, 0.0),
        );
        assert_eq!(
            solve_z_plane_support(
                &[bad],
                &feature::features_of_facets(&[bad]),
                Point3::ZERO,
                [0.0, 0.0, 0.0, 1.0],
            ),
            Err(SupportPlaneError::NonFiniteGeometry)
        );
    }
}
