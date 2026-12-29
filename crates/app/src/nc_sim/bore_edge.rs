//! #2221. Provenance: CamCraft's Q3 orientation, nose-centre moves and convex turning footprints.
use std::collections::{BTreeMap, BTreeSet};

use super::{NcFrame, NcSimOptions, NcSimReport, Planned, Section};
use crate::cl::{ArcPlane, Move};
use crate::stock_sim::{LathePlan, LatheProfile};
use crate::tools::{Tool, ToolKind};

/// An optional rounded straight cutting edge on a Q3 boring insert.
/// This is a declaration for one NC run. A bar diameter or the holder's
/// insert exclusion zone alone tells us nothing about the active edge.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BoreEdge {
    /// Straight tangent length, equal to the separation of the end centres.
    pub length_mm: f64,
    /// From the inward radial direction toward positive spindle Z.
    pub angle_deg: f64,
}

impl BoreEdge {
    /// The profile the field, contact check and drawn edge share.
    ///
    /// # Errors
    /// Refuses the wrong kind or orientation, invalid dimensions, and
    /// an insert reaching farther than its tool can carry.
    pub fn profile(self, tool: &Tool) -> Result<LatheProfile, String> {
        if tool.kind != ToolKind::Bore || tool.lathe_orientation() != Some(3) {
            return Err("a straight boring edge requires a Q3 boring tool".into());
        }
        let radius = tool.nose_radius;
        let profile = LatheProfile::BoreEdge { radius, length: self.length_mm, angle: self.angle_deg };
        profile.validate().map_err(|e| e.to_string())?;
        if !tool.diameter.is_finite() || self.length_mm + radius > tool.diameter {
            return Err("the boring edge plus nose radius exceeds the tool diameter".into());
        }
        Ok(profile)
    }

    fn bind(self, tool: &Tool, plan: Option<&mut LathePlan>) -> Result<(), String> {
        let profile = self.profile(tool)?;
        let lathe = plan.ok_or("a boring edge requires a turning section")?;
        if lathe.profile != (LatheProfile::Nose { radius: tool.nose_radius }) {
            return Err("the boring edge needs a matching nose-centre profile".into());
        }
        lathe.profile = profile;
        Ok(())
    }
}

/// A Q3 edge points toward decreasing work X. The field measures
/// outward from the spindle, so those directions agree only on the
/// positive side. Check the translated nose path, including rapids
/// and the inward cardinal of each G18 arc (u = Z, v = X).
fn on_boring_side(m: &Move, frame: &NcFrame) -> bool {
    use std::f64::consts::{FRAC_PI_2, TAU};
    let sign = frame.sign[0];
    let work = |x: f64| sign * (x - frame.origin[0]);
    if !m.is_finite() || work(m.from.x) < 0.0 || work(m.to.x) < 0.0 {
        return false;
    }
    let Some(arc) = m.arc else { return true };
    if arc.plane != ArcPlane::Xz {
        return false;
    }
    let (r, sweep) = arc.radius_sweep(m.from, m.to);
    if r <= 0.0 || sweep <= 0.0 {
        return false;
    }
    if work(arc.center.x) >= r {
        return true;
    }
    let start = (m.from.x - arc.center.x).atan2(m.from.z - arc.center.y);
    let inward = -sign * FRAC_PI_2;
    let delta = if arc.ccw { inward - start } else { start - inward };
    // CamCraft draws with the larger end radius. Check the projected
    // ends as well when rounded NC coordinates have unequal radii.
    delta.rem_euclid(TAU) > sweep
        && [0.0, 1.0].into_iter().all(|f| arc.point_at(m.from, m.to, f).is_some_and(|p| work(p.x) >= 0.0))
}

pub(super) fn apply(edges: &BTreeMap<u32, BoreEdge>, sections: &[Section<'_>], planned: &mut [Planned]) -> Result<(), String> {
    if edges.is_empty() {
        return Ok(());
    }
    if sections.len() != planned.len() {
        return Err("the boring edge needs one plan per section".into());
    }
    let mut unused: BTreeSet<_> = edges.keys().copied().collect();
    for (s, p) in sections.iter().zip(planned) {
        let number = s.tool.number;
        let Some(edge) = edges.get(&number) else {
            continue;
        };
        edge.bind(&s.tool.tool, p.lathe.as_mut()).map_err(|why| format!("T{number}: {why}"))?;
        for (m, line) in p.moves.iter().zip(&s.src.move_lines) {
            if !on_boring_side(m, &s.frame) {
                return Err(format!("line {line}: T{number} needs a Q3 nose centre at nonnegative work X throughout the move"));
            }
        }
        unused.remove(&number);
    }
    if let Some(n) = unused.first() {
        return Err(format!("T{n}: no section uses this boring edge"));
    }
    Ok(())
}

impl NcSimOptions {
    pub(crate) fn describe_edges(&self, report: &mut NcSimReport) {
        for (number, edge) in &self.bore_edges {
            report.notes.push(format!(
                "T{number} uses a declared {} mm boring edge at {}° from inward radial toward +Z, rounded at both ends with the nose radius.",
                edge.length_mm, edge.angle_deg
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::Point3;
    use crate::stock_sim::LatheAxis;

    #[test]
    fn q3_checks_the_signed_nose_centre_and_inside_of_a_g18_arc() {
        use crate::{cl::MoveKind, geo2d::Point2};
        for sign in [1.0, -1.0] {
            let frame = NcFrame { origin: [10.0, 0.0, 0.0], flip: [sign < 0.0, false, false], sign: [sign, 1.0, 1.0] };
            let at = |r, z| Point3::new(10.0 + sign * r, 0.0, z);
            let leg = Move::new(MoveKind::Rapid, at(1.0, 2.0), at(-1.0, -2.0), None);
            assert!(!on_boring_side(&leg, &frame));
            let pass = Move::new(MoveKind::Feed, at(1.0, 2.0), at(1.0, -2.0), None);
            assert!(on_boring_side(&pass, &frame));
            let centre = Point2::new(10.0 + sign, 0.0);
            assert!(on_boring_side(&pass.with_arc_in(centre, sign > 0.0, ArcPlane::Xz), &frame));
            assert!(!on_boring_side(&pass.with_arc_in(centre, sign < 0.0, ArcPlane::Xz), &frame));
        }
    }

    #[test]
    fn only_a_matching_boring_station_gets_the_edge() {
        let (_, mut tool) = crate::tools::catalog().into_iter().find(|(n, _)| *n == "DR-0600").expect("drill");
        let edge = BoreEdge { length_mm: 2.0, angle_deg: 15.0 };
        let axis = LatheAxis::new(Point3::ZERO, [0.0, 0.0, -1.0]).expect("spindle");
        let mut plan = LathePlan { axis, profile: LatheProfile::Nose { radius: 0.4 } };
        assert!(edge.bind(&tool, Some(&mut plan)).is_err());
        assert!(apply(&BTreeMap::from([(8, edge)]), &[], &mut []).expect_err("absent").contains("T8"));
        tool.kind = ToolKind::Bore;
        tool.nose_radius = 0.4;
        tool.orientation = Some(2);
        assert!(edge.bind(&tool, Some(&mut plan)).is_err());
        tool.orientation = Some(3);
        assert!(edge.bind(&tool, None).is_err());
        assert!(BoreEdge { length_mm: tool.diameter, ..edge }.profile(&tool).is_err());
        assert!(BoreEdge { angle_deg: f64::NAN, ..edge }.profile(&tool).is_err());
        edge.bind(&tool, Some(&mut plan)).expect("matching plan");
        assert_eq!(plan.axis, axis);
        assert_eq!(plan.feature(), 0.4);
        assert_eq!(plan.profile, LatheProfile::BoreEdge { radius: 0.4, length: 2.0, angle: 15.0 });
        assert!(edge.bind(&tool, Some(&mut plan)).is_err());
    }
}
