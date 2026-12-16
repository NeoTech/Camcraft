//! CamCraft integration tests for cutting. Grouped from the original application suites.
//! Gate map: details in the individual test modules below.
//! app::commands
//! app::cutting_rows
//! app::machine
//! app::operation
//! app::posting
//! app::project
//! app::tool_library
//! motion::plasma
//! post::cnc_torch
//! post::machine
//! post::machine::plasma

#[path = "cutting_cases/plasma_cut_data.rs"]
mod plasma_cut_data;
#[path = "cutting_cases/plasma_machine.rs"]
mod plasma_machine;
#[path = "cutting_cases/plasma_post_refusals.rs"]
mod plasma_post_refusals;
#[path = "cutting_cases/plasma_profile.rs"]
mod plasma_profile;
#[path = "cutting_cases/waterjet_machine.rs"]
mod waterjet_machine;
