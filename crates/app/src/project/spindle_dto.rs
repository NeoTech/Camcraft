//! The cached spindle speed changes (#6684, `crate::cl::SpindleChange`)
//! in the project file. Our own format; the additive law of the comps
//! and probes keys: absent is none - every path that runs at one speed,
//! and every cache before the record existed.

use serde::{Deserialize, Serialize};

use crate::cl::SpindleChange;
use crate::geometry::Point3;

/// One cached change: the move index, the stated rpm (absent is back to
/// the operation's own speed) and the witness point, exact (#5790).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct SpindleChangeDto {
    pub at: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rpm: Option<f64>,
    pub from: [f64; 3],
}

impl SpindleChangeDto {
    pub(super) fn from_change(c: &SpindleChange) -> Self {
        SpindleChangeDto { at: c.at as u64, rpm: c.rpm, from: [c.from.x, c.from.y, c.from.z] }
    }
}

/// The changes of a loaded path, as the file states them. A change that
/// does not sit on its move is kept, not dropped: the post then refuses
/// the operation by name, where a dropped change would cut the boundary
/// pass at the tool's speed without a word.
pub(super) fn load(dtos: &[SpindleChangeDto]) -> Vec<SpindleChange> {
    dtos.iter()
        .map(|c| SpindleChange {
            at: usize::try_from(c.at).unwrap_or(usize::MAX),
            rpm: c.rpm,
            from: Point3::new(c.from[0], c.from[1], c.from[2]),
        })
        .collect()
}
