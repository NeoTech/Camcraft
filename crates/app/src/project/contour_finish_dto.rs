//! The 2D Contour finish sequence's file mirror (#4303): the radial
//! finish allowance, the finishing passes and the spring passes.
//! Provenance: our own file format (`project/mod.rs`); the names are ours.

use super::*;

use crate::machining2d::ContourFinish;
use super::file::PROJECT_VERSION;
use super::open_feeds_version::OPEN_FEEDS_PROJECT_VERSION;

/// The opt-in final-depth record must not be silently dropped by older readers.
pub const CONTOUR_FINAL_DEPTH_PROJECT_VERSION: u32 = 117;
const _: () = assert!(CONTOUR_FINAL_DEPTH_PROJECT_VERSION > OPEN_FEEDS_PROJECT_VERSION);
const _: () = assert!(PROJECT_VERSION == 88);

pub(super) fn holds(entities: &[EntityDto]) -> bool {
    entities.iter().filter_map(|e| e.operation.as_ref()).any(|op| {
        matches!(&op.params, ParamsDto::Contour { finish: Some(f), .. } if f.at_final_depth)
    })
}

fn default_allowance() -> f64 {
    ContourFinish::DEFAULT.allowance
}

fn default_passes() -> u32 {
    ContourFinish::DEFAULT.passes
}

fn is_false(v: &bool) -> bool { !*v }

/// An absent key takes the value a newly enabled sequence starts from,
/// so `"finish": {}` enables the sequence at its defaults.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ContourFinishDto {
    #[serde(default = "default_allowance")]
    pub allowance: f64,
    #[serde(default = "default_passes")]
    pub passes: u32,
    #[serde(default)]
    pub spring_passes: u32,
    #[serde(default, skip_serializing_if = "is_false")]
    pub at_final_depth: bool,
}

impl From<ContourFinish> for ContourFinishDto {
    fn from(f: ContourFinish) -> Self {
        ContourFinishDto { allowance: f.allowance, passes: f.passes, spring_passes: f.spring_passes, at_final_depth: f.at_final_depth }
    }
}

impl From<ContourFinishDto> for ContourFinish {
    fn from(d: ContourFinishDto) -> Self {
        ContourFinish { allowance: d.allowance, passes: d.passes, spring_passes: d.spring_passes, at_final_depth: d.at_final_depth }
    }
}
