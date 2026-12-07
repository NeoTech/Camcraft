//! The read-back suite of `camcraft-gcode`: rules over a parsed program use both readers, so the plan and the rules share one binary.
//! Provenance: RS-274/NGC (NISTIR 6556), ISO 6983, and the recorded CL goldens of `crates/app/tests/golden` (CamCraft's own).
//! Gate map: covers camcraft_gcode::readback::{plan}.

mod plan;
