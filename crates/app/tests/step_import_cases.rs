//! CamCraft integration tests for step import. Grouped from the original application suites.
//! Gate map: details in the individual test modules below.
//! app::commands
//! app::commands::import_model
//! app::geometry
//! app::geometry::import
//! app::geometry::import::step
//! app::geometry::import::step_budget
//! app::geometry::import::step_division
//! app::geometry::import::step_guard
//! app::geometry::import::step_stretch
//! app::mcp
//! app::model_fidelity
//! app::project
//! app::script
//! camcraft_geometry::geometry::slice

#[path = "step_import_cases/import_bytes.rs"]
mod import_bytes;
#[path = "step_import_cases/import_outward.rs"]
mod import_outward;
#[path = "step_import_cases/import_step_doubly_curved.rs"]
mod import_step_doubly_curved;
#[path = "step_import_cases/import_step_spline_pole.rs"]
mod import_step_spline_pole;
#[path = "step_import_cases/step_budget.rs"]
mod step_budget;
#[path = "step_import_cases/step_chord_units.rs"]
mod step_chord_units;
#[path = "step_import_cases/step_fidelity.rs"]
mod step_fidelity;
