//! CamCraft integration tests for mcp requests. Grouped from the original application suites.
//! Gate map: details in the individual test modules below.
//! app::commands
//! app::mcp
//! app::mcp::accessory_tools
//! app::mcp::align_tools
//! app::mcp::cutter_tools
//! app::mcp::cutting_tools
//! app::mcp::tool_delete
//! app::mcp::tool_edit
//! app::mcp::tools
//! app::operation::tool_gate
//! app::project
//! app::project::ParamsDto

#[path = "mcp_requests_cases_1/mcp_accessory.rs"]
mod mcp_accessory;
#[path = "mcp_requests_cases_1/mcp_align_axes.rs"]
mod mcp_align_axes;
#[path = "mcp_requests_cases_1/mcp_chamfer_minimum_radius.rs"]
mod mcp_chamfer_minimum_radius;
#[path = "mcp_requests_cases_1/mcp_coolant.rs"]
mod mcp_coolant;
#[path = "mcp_requests_cases_1/mcp_cutting.rs"]
mod mcp_cutting;
#[path = "mcp_requests_cases_1/mcp_deburr.rs"]
mod mcp_deburr;
#[path = "mcp_requests_cases_1/mcp_delete_tool.rs"]
mod mcp_delete_tool;
#[path = "mcp_requests_cases_1/mcp_edit_tool.rs"]
mod mcp_edit_tool;
