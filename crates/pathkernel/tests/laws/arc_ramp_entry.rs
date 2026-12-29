//! #8324 law `arc_ramp_entry`: the vertical arc ramp entry in
//! `pathkernel::entry` stays inside the legal room, ends tangent to the
//! first cut at the bottom, keeps every chord slope at or below the asked
//! angle, and refuses by name (`ARC_RAMP_NO_ROOM`) when no radius fits
//! instead of substituting a straight ramp, helix or plunge.
//!
//! Provenance: our own design record `docs/decisions/8324-kernel-arc-ramp-entry.md`
//! and vertical circular ramp geometry (`crates/motion/src/entry_arc.rs`).

use super::common::{curve, square_region, tool};
use camcraft_pathkernel::entry::{
    ARC_RAMP_NO_ROOM, ArcChoice, Entry, EntryChoice, EntryKind, EntryPlanner, EntryStage, Heights, MaterialChoice,
};
use camcraft_pathkernel::guide::Family;
use camcraft_pathkernel::plan::Cut;
use camcraft_pathkernel::{Bounds, KernelRegion, MaterialSide, Point2, Region, Selection, Verdict, WorkPlane, region};

fn p(x: f64, y: f64) -> Point2 {
    Point2::new(x, y)
}

fn pocket(size: f64) -> KernelRegion {
    let half = 0.5 * size;
    let pts = vec![p(-half, -half), p(half, -half), p(half, half), p(-half, half)];
    let bounds = Bounds::new(Some(square_region(-half - 10.0, -half - 10.0, size + 20.0)), Region::empty(), 0.0, -10.0).unwrap();
    let sel = Selection::face(pts, vec![]).unwrap();
    region(&sel, MaterialSide::Inside, &bounds, WorkPlane::setup_xy(-4.0).unwrap(), tool(3.0, false), 0.0).unwrap()
}

fn plan(r: &KernelRegion, cut: &Cut, heights: Heights, angle_deg: f64) -> Result<Entry, &'static str> {
    let stage = EntryStage::new(heights, ArcChoice::new(5.0, 90.0).unwrap(), 0.005).unwrap();
    let choice = EntryChoice::new(EntryKind::ArcRamp, 0.0, vec![])
        .unwrap()
        .with_material(MaterialChoice::new(angle_deg, None).unwrap());
    let s: &dyn EntryPlanner = &stage;
    match s.entry(cut, r, &Region::empty(), &choice).map_err(|e| e.reason())? {
        Verdict::Done { out, fallbacks, .. } => {
            assert!(fallbacks.is_empty(), "asked arc ramp must have no fallback: {fallbacks:?}");
            Ok(out)
        }
        other => panic!("unexpected verdict: {other:?}"),
    }
}

#[test]
fn arc_ramp_stays_inside_room_is_tangent_at_bottom_and_respects_angle() {
    let r = pocket(80.0);
    let cut = Cut::new(curve(&[(10.0, 0.0), (20.0, 0.0)], false, 0, Family::Row), None).unwrap();
    let heights = Heights::new(4.0, 0.3, 10.0).unwrap();
    for angle_deg in [25.0, 45.0, 89.0] {
        let e = plan(&r, &cut, heights, angle_deg).unwrap_or_else(|why| panic!("angle {angle_deg}: {why}"));
        assert_eq!(e.kind(), EntryKind::ArcRamp);
        let start = e.approach().last().expect("approach point");
        let pts = e.descent();
        assert!(!pts.is_empty(), "non-empty descent");
        // Monotonically descending to the exact cut start.
        let mut prev = *start;
        for q in pts {
            let ds = (q.at().x - prev.at().x).hypot(q.at().y - prev.at().y);
            let dz = prev.depth() - q.depth();
            assert!(dz >= -1e-9, "angle {angle_deg}: climbed from {prev:?} to {q:?}");
            assert!(ds > 0.0, "angle {angle_deg}: non-zero XY step");
            let slope_deg = dz.atan2(ds).to_degrees();
            assert!(slope_deg <= angle_deg + 1e-4, "angle {angle_deg}: chord slope {slope_deg:.4} > limit");
            assert!((q.at().y - 0.0).abs() <= 1e-9, "angle {angle_deg}: stays in vertical plane of first cut");
            assert!(q.at().x >= prev.at().x - 1e-9, "angle {angle_deg}: moves forward along +u");
            prev = *q;
        }
        assert!((prev.at().x - 10.0).abs() <= 1e-9 && prev.at().y.abs() <= 1e-9 && prev.depth().abs() <= 1e-9);
        // Bottom chord is tangent to +u (small slope angle).
        let before_last = if pts.len() >= 2 { pts[pts.len() - 2] } else { *start };
        let ds = (prev.at().x - before_last.at().x).hypot(prev.at().y - before_last.at().y);
        let dz = (before_last.depth() - prev.depth()).abs();
        let bottom_deg = dz.atan2(ds).to_degrees();
        assert!(bottom_deg <= 5.0, "angle {angle_deg}: bottom tangent angle {bottom_deg:.3} too steep");
    }
}

#[test]
fn arc_ramp_refuses_by_name_when_room_is_too_short() {
    let r = pocket(20.0);
    // Only ~7 mm of legal center room along X, too short for a 10-degree arc dropping 4 mm.
    let cut = Cut::new(curve(&[(0.0, 0.0), (5.0, 0.0)], false, 0, Family::Row), None).unwrap();
    let heights = Heights::new(4.0, 0.3, 10.0).unwrap();
    assert_eq!(plan(&r, &cut, heights, 10.0), Err(ARC_RAMP_NO_ROOM));
}
