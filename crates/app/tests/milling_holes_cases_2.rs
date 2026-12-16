//! CamCraft integration tests for milling holes. Grouped from the original application suites.
//! Gate map: details in the individual test modules below.
//! app::commands
//! app::mcp::edit
//! app::mcp::job
//! app::operation
//! app::operation::drill_size
//! app::operation::generate
//! app::operation::material
//! app::operation::material_source
//! app::posting
//! app::posting_family
//! app::project
//! app::rest
//! app::stock_sim
//! app::tool_library
//! camcraft_app::commands
//! camcraft_app::machine
//! camcraft_app::operation
//! camcraft_app::posting
//! post::machine
//! sim::stock_sim
//! sim::verify
//! sim::verify::section
//! sim::verify::solid
//! tools::tools

#[path = "milling_holes_cases_2/drill_prior_kinds.rs"]
mod drill_prior_kinds;
#[path = "milling_holes_cases_2/drill_reach_fit.rs"]
mod drill_reach_fit;
#[path = "milling_holes_cases_2/drill_undersize.rs"]
mod drill_undersize;
#[path = "milling_holes_cases_2/drilling_axial.rs"]
mod drilling_axial;
#[path = "milling_holes_cases_2/tap_hand.rs"]
mod tap_hand;
#[path = "milling_holes_cases_2/tap_sim.rs"]
mod tap_sim;
#[path = "milling_holes_cases_2/thread_mill_rim.rs"]
mod thread_mill_rim;
