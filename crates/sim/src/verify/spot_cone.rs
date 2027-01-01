//! The explicitly authored Spot-to-diameter cone (#10427). Provenance:
//! elementary cone geometry and the scoped cutting-volume rule; no vendor source.

use crate::cl::{Move, MoveKind, normalize_axis};
use crate::geo2d::Point2;
use super::probe::{Atom, Prof};

/// A mouth at the selected hole entry and the exact tip the tool point derives.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpotCone {
    pub xy: Point2,
    pub mouth_z: f64,
    pub tip_z: f64,
    pub radius: f64,
}

impl SpotCone {
    /// Only the selected axis and exact axial cutting descent may claim this cone.
    pub(super) fn on(&self, m: &Move) -> bool {
        let at = |p: crate::geometry::Point3| (p.x - self.xy.x).abs() <= 1e-6 && (p.y - self.xy.y).abs() <= 1e-6;
        self.radius.is_finite() && self.radius > 0.0 && self.mouth_z.is_finite() && self.tip_z.is_finite()
            && self.tip_z < self.mouth_z && m.arc.is_none()
            && matches!(m.kind, MoveKind::Feed | MoveKind::Plunge)
            && m.axis.and_then(normalize_axis).is_none_or(|a| a == [0.0, 0.0, 1.0])
            && at(m.from) && at(m.to) && m.from.z > self.tip_z + 1e-6
            && (m.to.z - self.tip_z).abs() <= 1e-6 && m.from.z > m.to.z
    }

    pub(super) fn cone_atom(&self, a: &Atom) -> bool {
        matches!(a.prof, Prof::Cone { k, .. } if k.is_finite() && k > 0.0
            && (k * (self.mouth_z - self.tip_z) - self.radius).abs() <= 1e-6
            && a.z0.abs() <= 1e-9 && a.z1 + 1e-6 >= self.mouth_z - self.tip_z)
    }

    pub(super) fn retract(&self, m: &Move, prev: Option<&Move>) -> bool {
        let Some(p) = prev.filter(|p| self.on(p)) else { return false; };
        m.kind == MoveKind::Rapid && m.arc.is_none() && m.from == p.to && m.to.x == m.from.x
            && m.to.y == m.from.y && m.to.z > m.from.z + 1e-6
            && m.axis.and_then(normalize_axis).is_none_or(|a| a == [0.0, 0.0, 1.0])
    }

    /// The column's whole cut must be inside the cone, not just its center.
    pub fn contains_cut(&self, x: f64, y: f64, part_z: f64, cut_z: f64) -> bool {
        let depth = self.mouth_z - self.tip_z;
        if !(depth > 0.0 && part_z.is_finite() && cut_z.is_finite() && part_z <= self.mouth_z + 1e-6 && cut_z >= self.tip_z - 1e-6) { return false; }
        let r = (x - self.xy.x).hypot(y - self.xy.y);
        let at_part = (part_z - self.tip_z) * self.radius / depth;
        r <= at_part + 1e-6 && part_z - cut_z <= (at_part - r) * depth / self.radius + 1e-6
    }
}

#[cfg(test)]
mod tests {
        use super::*;
        use crate::cl::{Toolpath, Move};
        use crate::geometry::{Point3, Triangle};
        use crate::verify::{Cutter, SolidLaw, ToolGeom, Warning, solid_hits_spotted};

        fn cube(x: f64, z: f64) -> Vec<Triangle> {
            let p = [Point3::new(x - 0.2, -0.5, z), Point3::new(x + 0.2, -0.5, z),
                Point3::new(x + 0.2, 0.5, z), Point3::new(x - 0.2, 0.5, z),
                Point3::new(x - 0.2, -0.5, z + 0.8), Point3::new(x + 0.2, -0.5, z + 0.8),
                Point3::new(x + 0.2, 0.5, z + 0.8), Point3::new(x - 0.2, 0.5, z + 0.8)];
            [(0,2,1),(0,3,2),(4,5,6),(4,6,7),(0,1,5),(0,5,4),(1,2,6),(1,6,5),(2,3,7),(2,7,6),(3,0,4),(3,4,7)]
                .iter().map(|&(a,b,c)| Triangle::new(p[a],p[b],p[c])).collect()
        }

        #[test]
        fn a_spot_cone_keeps_outside_material_and_rapids_separate() {
            let cone = SpotCone { xy: Point2::new(0.0,0.0), mouth_z: 12.0, tip_z: 9.25, radius: 2.75 };
            let g = ToolGeom { radius: 3.0, nose_radius: 0.0, flute_len: 12.0, shank_radius: 3.0, shank_len: 40.0, holder_radius: 10.0, holder_len: 60.0 };
            let cutter = Cutter { tip_angle: 90.0, ..Cutter::flat(&g) };
            let law = SolidLaw { step: 0.25, allow: 0.01, hole_walls: false };
            let path = Toolpath { moves: vec![
                Move::new(MoveKind::Plunge, Point3::new(0.0,0.0,14.0), Point3::new(0.0,0.0,9.25), Some(80.0)),
                Move::new(MoveKind::Rapid, Point3::new(0.0,0.0,12.1), Point3::new(4.0,0.0,12.1), None),
                Move::new(MoveKind::Feed, Point3::new(0.0,0.0,14.0), Point3::new(0.0,0.0,9.25), Some(80.0)),
                Move::new(MoveKind::Rapid, Point3::new(4.0,0.0,12.1), Point3::new(0.0,0.0,12.1), None),
            ], ..Default::default() };
            let outside = cube(2.6,12.05);
            let w = solid_hits_spotted(&path, &outside, &cutter, &law, &[], &[cone]);
            assert_eq!(w, [Warning::Gouge { at: 0 }, Warning::RapidInPart { at: 1 },
                Warning::Gouge { at: 2 }, Warning::RapidInPart { at: 3 }]);
            let off = SpotCone { xy: Point2::new(10.0,0.0), ..cone };
            assert!(solid_hits_spotted(&path, &outside, &cutter, &law, &[], &[off]).contains(&Warning::Gouge { at: 0 }));
        }
}
