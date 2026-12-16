//! CamCraft integration tests for geometry inputs. Grouped from the original application suites.
//! Gate map: details in the individual test modules below.
//! app::commands
//! app::fidelity_note
//! app::mesh_solids
//! app::model
//! app::model_fidelity
//! app::operation
//! app::posting
//! app::posting_program
//! app::project
//! app::schema
//! app::sketch
//! app::sketch_bounds
//! app::sketch_model
//! geometry::sketch_data

#[path = "geometry_inputs_cases_2/model_fidelity_cause.rs"]
mod model_fidelity_cause;
#[path = "geometry_inputs_cases_2/model_fidelity_causes.rs"]
mod model_fidelity_causes;
#[path = "geometry_inputs_cases_2/model_fidelity_wide.rs"]
mod model_fidelity_wide;
#[path = "geometry_inputs_cases_2/model_solid_ranges.rs"]
mod model_solid_ranges;
#[path = "geometry_inputs_cases_2/sketch_profile.rs"]
mod sketch_profile;
#[path = "geometry_inputs_cases_2/sketch_project.rs"]
mod sketch_project;
