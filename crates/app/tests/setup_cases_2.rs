//! CamCraft integration tests for setup. Grouped from the original application suites.
//! Gate map: details in the individual test modules below.
//! app::commands
//! app::commands::operation::setup_order
//! app::machine
//! app::mcp
//! app::mcp::order_tools
//! app::operation
//! app::posting
//! app::project
//! app::setup
//! app::setup_mount
//! app::setup_origin
//! app::setup_post_options
//! app::setup_relative
//! app::setup_sheet
//! app::setup_stock
//! app::setup_stock_view
//! app::stock_sim
//! app::tool_list_export
//! post::machine
//! sim::stock_sim

#[path = "setup_cases_2/setup_mount.rs"]
mod setup_mount;
#[path = "setup_cases_2/setup_mount_trace.rs"]
mod setup_mount_trace;
#[path = "setup_cases_2/setup_move_order.rs"]
mod setup_move_order;
#[path = "setup_cases_2/setup_post_options.rs"]
mod setup_post_options;
#[path = "setup_cases_2/setup_relative.rs"]
mod setup_relative;
#[path = "setup_cases_2/setup_reorder.rs"]
mod setup_reorder;
#[path = "setup_cases_2/setup_stock_source.rs"]
mod setup_stock_source;
#[path = "setup_cases_2/setup_stock_view.rs"]
mod setup_stock_view;
#[path = "setup_cases_2/setup_wcs.rs"]
mod setup_wcs;
