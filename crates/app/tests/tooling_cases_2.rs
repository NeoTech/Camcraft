//! CamCraft integration tests for tooling. Grouped from the original application suites.
//! Gate map: details in the individual test modules below.
//! app::commands
//! app::commands::tool
//! app::commands::tool_cutter
//! app::cutting_rows
//! app::geometry
//! app::mcp
//! app::mcp::cutter_tools
//! app::operation::tool_gate
//! app::project
//! app::schema
//! app::script
//! app::tool_body
//! app::tool_cutter
//! app::tool_library
//! app::tool_profile_dxf
//! geometry::dxf
//! tools::cutter_fit
//! tools::spun

#[path = "tooling_cases_2/tool_csys.rs"]
mod tool_csys;
#[path = "tooling_cases_2/tool_cutter_params.rs"]
mod tool_cutter_params;
#[path = "tooling_cases_2/tool_cutter_profile.rs"]
mod tool_cutter_profile;
#[path = "tooling_cases_2/tool_cutting_rows.rs"]
mod tool_cutting_rows;
#[path = "tooling_cases_2/tool_dxf_profile.rs"]
mod tool_dxf_profile;
#[path = "tooling_cases_2/tool_gate.rs"]
mod tool_gate;
#[path = "tooling_cases_2/tool_import_modes.rs"]
mod tool_import_modes;
