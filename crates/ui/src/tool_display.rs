//! Simulation-only materials shared by document operations and loaded NC.
//! Provenance: our fitted insert zones and spindle meridians.
use crate::viewport::{TOOL_HOLDER_CLASS, TOOL_INSERT_CLASS};
use camcraft_app::geometry::{Point3, Triangle};
use camcraft_app::tools::{Tool, ToolKind};
use std::sync::Arc;

pub(crate) mod flutes;

const SLACK: f64 = 1e-4;

fn classes(tris: &[Triangle], cutting: impl Fn(Point3) -> bool) -> Arc<[f32]> {
    let mut out = Vec::with_capacity(tris.len() * 3);
    for t in tris {
        let cls = if cutting(t.a) && cutting(t.b) && cutting(t.c) { TOOL_INSERT_CLASS } else { TOOL_HOLDER_CLASS };
        out.extend_from_slice(&[cls; 3]);
    }
    Arc::from(out)
}

/// Tag each vertex of a tool-frame lathe body: triangles wholly inside the
/// declared `insert_zone` `(lo, hi)` wear the carbide insert tint; the rest wear steel.
pub(crate) fn lathe_classes(facets: &[Triangle], zone: Option<([f64; 3], [f64; 3])>) -> Arc<[f32]> {
    let in_zone = |p: Point3, (lo, hi): ([f64; 3], [f64; 3])| {
        p.x >= lo[0] - SLACK
            && p.x <= hi[0] + SLACK
            && p.y >= lo[1] - SLACK
            && p.y <= hi[1] + SLACK
            && p.z >= lo[2] - SLACK
            && p.z <= hi[2] + SLACK
    };
    classes(facets, |p| zone.is_some_and(|z| in_zone(p, z)))
}

/// The conical point of a drill, the end face of a flat drill, or the
/// flute band of a mill. The rest of the assembly stays steel.
fn cutting_band(tool: &Tool) -> f64 {
    if tool.kind != ToolKind::Drill {
        return tool.flute_len;
    }
    if tool.is_flat_drill() || !(0.0..180.0).contains(&tool.tip_angle) || tool.tip_angle == 0.0 {
        return 0.0;
    }
    (tool.diameter * 0.5 / (tool.tip_angle * 0.5).to_radians().tan()).min(tool.flute_len)
}

pub(crate) fn spindle_classes(tris: &[Triangle], tool: &Tool) -> Arc<[f32]> {
    spindle_at(tris, tool, |p| p.z)
}

pub(crate) fn spindle_at(tris: &[Triangle], tool: &Tool, height: impl Fn(Point3) -> f64) -> Arc<[f32]> {
    let limit = cutting_band(tool) + SLACK;
    classes(tris, |p| height(p) <= limit)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lathe_and_spindle_classes_separate_cutting_faces_from_the_holder() {
        let insert = Triangle::new(Point3::ZERO, Point3::new(-3.0, 0.0, 0.5), Point3::new(-0.5, -2.0, 3.0));
        let holder = Triangle::new(Point3::new(-2.0, -4.0, 5.0), Point3::new(-10.0, -4.0, 15.0), Point3::new(-2.0, 4.0, 15.0));
        let zone = ([-5.0, -3.0, -1.0], [1.0, 0.5, 4.0]);
        let cls = lathe_classes(&[insert, holder], Some(zone));
        assert_eq!(&*cls, &[TOOL_INSERT_CLASS; 3].into_iter().chain([TOOL_HOLDER_CLASS; 3]).collect::<Vec<_>>());
        assert_eq!(&*lathe_classes(&[insert], None), &[TOOL_HOLDER_CLASS; 3]);

        let (_, mut drill) =
            camcraft_app::tools::catalog().into_iter().find(|(_, t)| t.kind == ToolKind::Drill).expect("catalog drill");
        drill.diameter = 32.0;
        drill.tip_angle = 118.0;
        drill.flute_len = 96.0;
        let tip = cutting_band(&drill);
        let flute = Triangle::new(Point3::ZERO, Point3::new(16.0, 0.0, tip), Point3::new(0.0, 16.0, tip));
        let shank = Triangle::new(Point3::new(16.0, 0.0, tip), Point3::new(16.0, 0.0, 96.0), Point3::new(0.0, 16.0, 96.0));
        let scls = spindle_classes(&[flute, shank], &drill);
        assert_eq!(&*scls, &[TOOL_INSERT_CLASS; 3].into_iter().chain([TOOL_HOLDER_CLASS; 3]).collect::<Vec<_>>());
        let mut flat = drill.clone();
        flat.tip_angle = 180.0;
        assert_eq!(cutting_band(&flat), 0.0);
        assert!(
            (tip - 16.0 / 59.0_f64.to_radians().tan()).abs() < 1e-6,
            "drill shades its conical point, not 96 mm of body: {tip}"
        );
    }
}
