//! CamCraft integration tests for tooling. Grouped from the original application suites.
//! Gate map: details in the individual test modules below.
//! app::commands
//! app::commands::tool
//! app::commands::tool_import
//! app::commands::tool_number
//! app::fixture_struck
//! app::machine
//! app::mcp
//! app::model
//! app::operation
//! app::operation::job
//! app::operation::stamp
//! app::posting
//! app::project
//! app::project::apply
//! app::project::file
//! app::schema
//! app::script
//! app::sim_tool_body
//! app::tool_body
//! app::tool_body_view
//! app::tool_cutter
//! app::tool_library
//! app::tool_list
//! app::tool_numbers
//! app::tool_reservations
//! app::tool_table
//! app::world
//! cl::cl
//! geometry::geometry::stock
//! post::machine::def
//! post::machine::parse
//! post::machine::reservations
//! post::machine::tooling
//! tools::tools

#[path = "tooling_cases_3/tool_list.rs"]
mod tool_list;
#[path = "tooling_cases_3/tool_neck_laws.rs"]
mod tool_neck_laws;
#[path = "tooling_cases_3/tool_reservations.rs"]
mod tool_reservations;
#[path = "tooling_cases_3/tool_reservations_extra.rs"]
mod tool_reservations_extra;
#[path = "tooling_cases_3/tool_reservations_version.rs"]
mod tool_reservations_version;
#[path = "tooling_cases_3/tool_spun_profile.rs"]
mod tool_spun_profile;
#[path = "tooling_cases_3/tool_table.rs"]
mod tool_table;
