//! Read-back of a posted program: the expected plan of the CL path, and the rules that hold the program to it.
//! Provenance: clean-room, from RS-274/NGC (NISTIR 6556) and ISO 6983 program semantics and machine-tool handbook practice for clearance planes and rapid traverse; CamCraft's own CL contract (crates/cl).

mod plan;

pub use plan::{
    plan_op, Envelope, ExpectedPlan, OpFacts, OpPlan, PlanCycle, PlanError, PlanFrame, PlanKind, PlanMove,
};
