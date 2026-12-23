//! The kind of an `OpParams` (split from `params.rs`, **400-line files**).
//!
//! Provenance: our own domain model; no vendor material consulted.

use super::{OpParams, OpType};

impl OpParams {
    #[must_use]
    pub fn kind(&self) -> OpType {
        match self {
            OpParams::Face { .. } => OpType::Face,
            OpParams::Contour { .. } => OpType::Contour,
            OpParams::Pocket { .. } => OpType::Pocket,
            OpParams::Adaptive2D { .. } => OpType::Adaptive2D,
            OpParams::Offset2D { .. } => OpType::Offset2D,
            OpParams::Engrave { .. } => OpType::Engrave,
            OpParams::VCarve { .. } => OpType::VCarve,
            OpParams::Chamfer2D { .. } => OpType::Chamfer2D,
            OpParams::Circular { .. } => OpType::Circular,
            OpParams::Slot { .. } => OpType::Slot,
            OpParams::Trace { .. } => OpType::Trace,
            OpParams::Drill { .. } => OpType::Drill,
            OpParams::Pocket3D { .. } => OpType::Pocket3D,
            OpParams::Finish3D { .. } => OpType::Finish3D,
            OpParams::Deburr { .. } => OpType::Deburr,
            OpParams::MultiAxisDeburr { .. } => OpType::MultiAxisDeburr,
            OpParams::Contour5D { .. } => OpType::Contour5D,
            OpParams::Parallel5D { .. } => OpType::Parallel5D,
            OpParams::Swarf { .. } => OpType::Swarf,
            OpParams::AdvancedSwarf { .. } => OpType::AdvancedSwarf,
            OpParams::RotaryContour { .. } => OpType::RotaryContour,
            OpParams::RotaryParallel { .. } => OpType::RotaryParallel,
            OpParams::RotaryOffset { .. } => OpType::RotaryOffset,
            OpParams::MultiAxisRough { .. } => OpType::MultiAxisRough,
            OpParams::Flow5D { .. } => OpType::Flow5D,
            OpParams::MultiAxisContour { .. } => OpType::MultiAxisContour,
            OpParams::Facing { .. } => OpType::Facing,
            OpParams::ProfileRough { .. } => OpType::ProfileRough,
            OpParams::ProfileFinish { .. } => OpType::ProfileFinish,
            OpParams::GrooveRough { .. } => OpType::GrooveRough,
            OpParams::GrooveFinish { .. } => OpType::GrooveFinish,
            OpParams::Part { .. } => OpType::Part,
            OpParams::Threading { .. } => OpType::Threading,
            OpParams::Chamfering { .. } => OpType::Chamfering,
            OpParams::TaperTurning { .. } => OpType::TaperTurning,
            OpParams::MultiPassTurning { .. } => OpType::MultiPassTurning,
            OpParams::FormTurning { .. } => OpType::FormTurning,
            OpParams::BoringTurning { .. } => OpType::BoringTurning,
            OpParams::Bore { .. } => OpType::Bore,
            OpParams::Thread { .. } => OpType::Thread,
            OpParams::Probe { .. } => OpType::Probe,
            OpParams::PlasmaProfile(_) => OpType::PlasmaProfile,
            OpParams::WaterjetProfile(_) => OpType::WaterjetProfile,
            OpParams::LaserProfile(_) => OpType::LaserProfile,
            OpParams::CenterPunch(_) => OpType::CenterPunch,
            OpParams::Custom(_) => OpType::Custom,
            OpParams::WireContour(_) => OpType::WireContour,
            OpParams::SinkerBurn(_) => OpType::SinkerBurn,
            OpParams::SinkerSideBurn(_) => OpType::SinkerSideBurn,
            OpParams::SlotUndercut(_) => OpType::SlotUndercut,
            OpParams::TrochoidalSlot { .. } => OpType::TrochoidalSlot,
            OpParams::RotaryFlow { .. } => OpType::RotaryFlow,
            OpParams::RotaryGuided { .. } => OpType::RotaryGuided,
        }
    }
}
