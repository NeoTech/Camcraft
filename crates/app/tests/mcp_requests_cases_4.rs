//! CamCraft integration tests for mcp requests. Grouped from the original application suites.
//! Gate map: details in the individual test modules below.
//! app::commands
//! app::commands::sheet_job
//! app::mcp
//! app::mcp::body_tools
//! app::mcp::job
//! app::mcp::setup_tools
//! app::mcp::sheet_job_tools
//! app::mcp::thread_infeed_tools
//! app::mcp::tool_number_tools
//! app::mcp::tools
//! app::mcp::wcs_tools
//! app::mcp::workholding_tools
//! app::pick::roles
//! app::posting
//! app::project
//! app::setup_offsets
//! app::sheet_job

#[path = "mcp_requests_cases_4/mcp_setup_mount_trace.rs"]
mod mcp_setup_mount_trace;
#[path = "mcp_requests_cases_4/mcp_setup_moves.rs"]
mod mcp_setup_moves;
#[path = "mcp_requests_cases_4/mcp_sheet_job.rs"]
mod mcp_sheet_job;
#[path = "mcp_requests_cases_4/mcp_thread_infeed.rs"]
mod mcp_thread_infeed;
#[path = "mcp_requests_cases_4/mcp_tool_body.rs"]
mod mcp_tool_body;
#[path = "mcp_requests_cases_4/mcp_tool_number.rs"]
mod mcp_tool_number;
#[path = "mcp_requests_cases_4/mcp_units.rs"]
mod mcp_units;
#[path = "mcp_requests_cases_4/mcp_wcs_features.rs"]
mod mcp_wcs_features;
#[path = "mcp_requests_cases_4/mcp_work_offset.rs"]
mod mcp_work_offset;
#[path = "mcp_requests_cases_4/mcp_workholding.rs"]
mod mcp_workholding;
