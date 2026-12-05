//! Replay of an upright milling connector as three timed rapid legs (#2902).

use super::{Seg, Traverse, delta, point_along};
use crate::geometry::Point3;

/// A lift, XY traverse and drop represented by one timeline segment.
#[derive(Clone, Debug, PartialEq)]
pub struct ClearanceRapid {
    z: f64,
    up: f64,
    across: f64,
    down: f64,
}

impl ClearanceRapid {
    pub(super) fn new(from: Point3, to: Point3, z: f64, tr: &Traverse) -> Self {
        let up = tr.rapid_secs(Point3::new(0.0, 0.0, z - from.z));
        let across = tr.rapid_secs(delta(from, Point3::new(to.x, to.y, from.z)));
        let down = tr.rapid_secs(Point3::new(0.0, 0.0, to.z - z));
        Self { z, up, across, down }
    }

    pub(super) fn secs(&self) -> f64 {
        self.up + self.across + self.down
    }

    pub(super) fn at(&self, seg: &Seg, t: f64) -> Point3 {
        let raised = Point3::new(seg.from.x, seg.from.y, self.z);
        let over = Point3::new(seg.to.x, seg.to.y, self.z);
        if t < self.up {
            point_along(seg.from, raised, None, t / self.up)
        } else if t < self.up + self.across {
            point_along(raised, over, None, (t - self.up) / self.across)
        } else if self.down > 0.0 {
            let fraction = ((t - (self.up + self.across)) / self.down).clamp(0.0, 1.0);
            point_along(over, seg.to, None, fraction)
        } else {
            seg.to
        }
    }
}
