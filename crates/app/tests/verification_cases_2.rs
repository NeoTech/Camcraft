//! CamCraft integration tests for verification. Grouped from the original application suites.
//! Gate map: details in the individual test modules below.
//! app::commands
//! app::commands::tool_body
//! app::machine
//! app::operation
//! app::operation::kinds
//! app::operation::probe_op
//! app::posting
//! app::posting::machine_value
//! app::setup::operation_order
//! app::sim_tool_body
//! app::stock_play
//! app::tool_body
//! app::tool_body_view
//! camcraft_sim::play_head::progress
//! camcraft_sim::play_index
//! camcraft_sim::sim
//! motion::probing
//! post::machine
//! sim::verify

#[path = "verification_cases_2/probe_pick.rs"]
mod probe_pick;
#[path = "verification_cases_2/probe_reach.rs"]
mod probe_reach;
#[path = "verification_cases_2/probe_search.rs"]
mod probe_search;
#[path = "verification_cases_2/probe_spindle_range.rs"]
mod probe_spindle_range;
#[path = "verification_cases_2/sim_op_step_stock.rs"]
mod sim_op_step_stock;
#[path = "verification_cases_2/sim_tool_body.rs"]
mod sim_tool_body;
#[path = "verification_cases_2/sim_tool_drawn_holder.rs"]
mod sim_tool_drawn_holder;
