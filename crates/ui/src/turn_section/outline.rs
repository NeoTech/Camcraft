//! Target cross-section in the same world plane as the signed stock.
//! Provenance: linear edge interpolation on CamCraft's existing target
//! triangle mesh. This is a section of the model, never a spun profile.

use super::Meridian;
use camcraft_app::{geometry::Point3, stock_sim::Stock};
use std::sync::{Arc, Weak};

/// Endpoints in world Z and signed distance from the section axis.
pub(crate) type Edge = [[f64; 2]; 2];

#[derive(Default)]
pub(crate) struct Cache {
    entry: Option<Entry>,
    #[cfg(test)]
    builds: usize,
}

struct Entry {
    target: Weak<Stock>,
    center: [f64; 2],
    plane: Meridian,
    edges: Option<Arc<[Edge]>>,
}

impl Cache {
    pub(crate) fn get(&mut self, target: &Arc<Stock>, center: [f64; 2], plane: Meridian) -> Option<Arc<[Edge]>> {
        let id = Arc::downgrade(target);
        if let Some(e) = &self.entry
            && e.target.ptr_eq(&id)
            && e.center == center
            && e.plane == plane
        {
            return e.edges.clone();
        }
        #[cfg(test)]
        {
            self.builds += 1;
        }
        let edges = outline(target, center, plane);
        self.entry = Some(Entry { target: id, center, plane, edges: edges.clone() });
        edges
    }
}

fn outline(target: &Stock, center: [f64; 2], plane: Meridian) -> Option<Arc<[Edge]>> {
    let _span = crate::frame_cost::span("stock/turn_outline");
    let mut edges = Vec::new();
    let local = |p: Point3| match plane {
        Meridian::X => [p.z, p.x - center[0], p.y - center[1]],
        Meridian::Y => [p.z, p.y - center[1], p.x - center[0]],
    };
    for facet in target.field()?.facets() {
        let vs = [local(facet.a), local(facet.b), local(facet.c)];
        if let Some(edge) = cut(vs) {
            // Bound drawing cost. Never show a partial target outline.
            if edges.len() == 8192 {
                return None;
            }
            edges.push(edge);
        }
    }
    Some(edges.into())
}

/// Slice on the positive side of a coincident face. The half-open
/// convention avoids drawing its internal triangulation. Point contacts
/// do not form an edge.
fn cut(vs: [[f64; 3]; 3]) -> Option<Edge> {
    let mut points = [[0.; 2]; 2];
    let mut n = 0;
    for i in 0..3 {
        let (a, b) = (vs[i], vs[(i + 1) % 3]);
        if (a[2] > 0.) == (b[2] > 0.) {
            continue;
        }
        let (lo, hi) = if a[2] <= 0. { (a, b) } else { (b, a) };
        let t = -lo[2] / (hi[2] - lo[2]);
        points[n] = [lo[0] + t * (hi[0] - lo[0]), lo[1] + t * (hi[1] - lo[1])];
        n += 1;
    }
    (n == 2 && points[0] != points[1] && points.iter().flatten().all(|v| v.is_finite())).then_some(points)
}

#[cfg(test)]
mod tests {
    use super::*;
    use camcraft_app::{
        stock::StockShape,
        stock_sim::{Backend, FIELD_BAND},
    };

    #[test]
    fn interpolates_crossings_and_omits_point_contacts_and_face_diagonals() {
        let tri = [[0., 0., -1.], [4., 0., 1.], [0., 4., 1.]];
        assert_eq!(cut(tri), Some([[2., 0.], [0., 2.]]));
        assert!(cut([[0., 0., 0.], [4., 0., 1.], [0., 4., 1.]]).is_none());
        assert!(cut([[0., 0., 0.], [4., 0., 0.], [0., 4., 0.]]).is_none());
        assert_eq!(cut([[0., 0., 0.], [4., 0., 0.], [0., 4., 1.]]), Some([[4., 0.], [0., 0.]]));
    }

    #[test]
    fn cached_target_follows_center_plane_and_replacement() {
        let stock = || {
            Arc::new(
                Stock::from_shape(Backend::Field { band: FIELD_BAND }, &StockShape::Box { dx: 4., dy: 6., dz: 8. }, 0.5).unwrap(),
            )
        };
        let part = stock();
        let mut cache = Cache::default();
        let first = cache.get(&part, [0., 0.], Meridian::X).unwrap();
        assert!(!first.is_empty());
        assert!(Arc::ptr_eq(&first, &cache.get(&part, [0., 0.], Meridian::X).unwrap()));
        assert_eq!(cache.builds, 1);
        let span = |edges: &[Edge]| edges.iter().flatten().map(|p| p[1]).fold(f64::NEG_INFINITY, f64::max);
        assert_eq!(span(&first), 2.);
        assert_eq!(span(&cache.get(&part, [0., 0.], Meridian::Y).unwrap()), 3.);
        assert!(cache.get(&part, [7., 0.], Meridian::Y).unwrap().is_empty());
        assert!(cache.get(&stock(), [7., 0.], Meridian::Y).unwrap().is_empty());
        assert_eq!(cache.builds, 4);
    }
}
