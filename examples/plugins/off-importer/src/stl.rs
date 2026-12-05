//! The ASCII STL text of a triangle mesh: a `solid` line, one `facet normal` block for each triangle with
//! its unit normal and three vertices, and an `endsolid` line. A triangle with no area has no normal and
//! is left out; the writer counts it for the loss report.
//! Provenance: the public description of the STL format (3D Systems' StereoLithography Interface
//! Specification, the ASCII form). Written fresh for CamCraft.

use crate::off::Mesh;

/// The STL text of `mesh` named `name`, and the number of triangles with no area that were left out.
pub fn write(mesh: &Mesh, name: &str) -> (String, usize) {
    let mut text = format!("solid {name}\n");
    let mut left_out = 0;
    for t in &mesh.triangles {
        let [a, b, c] = t.map(|i| mesh.vertices[i]);
        let Some(n) = unit_normal(a, b, c) else {
            left_out += 1;
            continue;
        };
        text.push_str(&format!(" facet normal {} {} {}\n  outer loop\n", n[0], n[1], n[2]));
        for p in [a, b, c] {
            text.push_str(&format!("   vertex {} {} {}\n", p[0], p[1], p[2]));
        }
        text.push_str("  endloop\n endfacet\n");
    }
    text.push_str(&format!("endsolid {name}\n"));
    (text, left_out)
}

/// The unit normal of the triangle (right-hand rule), or `None` when it has no area.
fn unit_normal(a: [f64; 3], b: [f64; 3], c: [f64; 3]) -> Option<[f64; 3]> {
    let u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let v = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
    let n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
    let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
    (len.is_finite() && len > 0.0).then(|| n.map(|x| x / len))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_triangle_with_no_area_is_left_out() {
        let mesh = Mesh {
            vertices: vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [2.0, 0.0, 0.0]],
            triangles: vec![[0, 1, 2], [0, 1, 3]],
            ..Mesh::default()
        };
        let (text, left_out) = write(&mesh, "t");
        assert_eq!(left_out, 1);
        assert_eq!(text.matches("facet normal 0 0 1").count(), 1, "{text}");
        assert!(text.starts_with("solid t\n") && text.ends_with("endsolid t\n"));
    }
}
