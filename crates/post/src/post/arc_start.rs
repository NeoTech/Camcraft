//! Whether the tool position before an arc is known (issue #4680), and
//! whether a program can state the arc at all (issue #10285).
//!
//! Provenance: original. The rule follows the `.cnc` stream format
//! (`docs/CNC-INTERMEDIATE.md`) and general probing practice: a skip
//! move stops where the stylus trips, not at its nominal point. The
//! stream writer (`cnc::serialize`) and the post engine share this one
//! rule, so a saved stream cannot post an arc that the writer refuses.

use super::cnc::MoveRec;
use crate::geo2d::Point2;
use crate::geometry::Point3;

const WARNING_PREFIX: &str = "arc at record ";
const WARNING_REASON: &str = " refused: start position is unknown";

/// The counted warning for an arc omitted at `record` (1-based).
pub fn warning(record: usize) -> String {
    format!("{WARNING_PREFIX}{record}{WARNING_REASON}")
}

/// The engine omitted an arc for any reason ([`ArcStart::refusal`]). The
/// standalone post must refuse even when it would only report other warnings.
pub fn is_refused_arc_warning(text: &str) -> bool {
    text.strip_prefix(WARNING_PREFIX)
        .and_then(|rest| rest.split_once(" refused: "))
        .is_some_and(|(record, _)| record.parse::<usize>().is_ok())
}

/// The writer or the engine omitted an arc. The standalone post must
/// refuse even when it would only report other warnings.
pub fn is_unknown_arc_start_warning(text: &str) -> bool {
    text.strip_prefix(WARNING_PREFIX)
        .and_then(|rest| rest.strip_suffix(WARNING_REASON))
        .is_some_and(|record| record.parse::<usize>().is_ok())
}

/// The known tool position, axis by axis, in stream order.
///
/// - `StartX` / `StartY` / `StartZ` declare a start axis.
/// - An absolute move or cycle endpoint establishes the axes it gives.
/// - A probe record (touch, retreat, guard) makes all axes unknown.
///   Only an absolute move or cycle that gives all three axes ends that
///   state. A start parameter after a probe moves no tool, so it cannot
///   end it (the same section or a later one).
#[derive(Debug, Default, Clone)]
pub struct ArcStart {
    pos: [Option<f64>; 3],
    probed: bool,
}

impl ArcStart {
    /// A stream parameter. Only the three start names change the state.
    pub fn param(&mut self, name: &str, value: Option<f64>) {
        let axis = match name {
            "StartX" => 0,
            "StartY" => 1,
            "StartZ" => 2,
            _ => return,
        };
        if !self.probed {
            self.pos[axis] = value.filter(|v| v.is_finite());
        }
    }

    /// An absolute endpoint that the machine reaches.
    pub fn reach(&mut self, at: [f64; 3]) {
        self.pos = at.map(|axis| axis.is_finite().then_some(axis));
        if self.pos.iter().all(Option::is_some) {
            self.probed = false;
        }
    }

    /// A probe record: the actual stop point is not in the stream.
    pub fn probe(&mut self) {
        self.pos = [None; 3];
        self.probed = true;
    }

    /// The modal Z available to a rotary move that omits its Z word.
    pub fn known_z(&self) -> Option<f64> {
        self.pos[2]
    }

    /// Why the arc of `m`, at `record` (1-based), can not post: its start is
    /// unknown (#4680), or its radius is over the ceiling
    /// ([`crate::cl::ARC_RADIUS_MAX`], #10285). `None` for a straight move
    /// and for every other arc. The engine asks this before a script sees the
    /// record, so no script can write the centre words of such an arc.
    pub fn refusal(&self, record: usize, m: &MoveRec) -> Option<String> {
        let (cx, cy) = m.center?;
        let Some([x, y, z]) = self.start() else {
            return Some(warning(record));
        };
        let why = crate::cl::arc_refusal(Point3::new(x, y, z), Point3::new(m.x, m.y, m.z), Point2::new(cx, cy), m.plane)?;
        Some(format!("{WARNING_PREFIX}{record} refused: {why}"))
    }

    /// The start of the next motion, if all three axes are known.
    pub fn start(&self) -> Option<[f64; 3]> {
        match self.pos {
            [Some(x), Some(y), Some(z)] => Some([x, y, z]),
            _ => None,
        }
    }
}
