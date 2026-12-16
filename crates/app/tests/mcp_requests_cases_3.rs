//! CamCraft integration tests for mcp requests. Grouped from the original application suites.
//! Gate map: details in the individual test modules below.
//! app::commands
//! app::commands::delete_entity
//! app::commands::move_model
//! app::commands::operation::meta
//! app::commands::repair_model
//! app::mcp
//! app::mcp::accessory_tools
//! app::mcp::edit
//! app::mcp::model_tools
//! app::mcp::order_tools
//! app::mcp::plate_tools
//! app::mcp::render
//! app::mcp::rotary_tools
//! app::mcp::vise_tools
//! app::operation
//! app::operation::rotary_law
//! app::project
//! app::raster
//! app::setup_post_options

#[path = "mcp_requests_cases_3/mcp_model.rs"]
mod mcp_model;
#[path = "mcp_requests_cases_3/mcp_model_delete.rs"]
mod mcp_model_delete;
#[path = "mcp_requests_cases_3/mcp_order.rs"]
mod mcp_order;
#[path = "mcp_requests_cases_3/mcp_part_kerf.rs"]
mod mcp_part_kerf;
#[path = "mcp_requests_cases_3/mcp_plate.rs"]
mod mcp_plate;
#[path = "mcp_requests_cases_3/mcp_post_options.rs"]
mod mcp_post_options;
#[path = "mcp_requests_cases_3/mcp_render.rs"]
mod mcp_render;
#[path = "mcp_requests_cases_3/mcp_rotary_flow.rs"]
mod mcp_rotary_flow;
#[path = "mcp_requests_cases_3/mcp_rotary_stack.rs"]
mod mcp_rotary_stack;
#[path = "mcp_requests_cases_3/mcp_self_centering_vise.rs"]
mod mcp_self_centering_vise;
