//! CamCraft integration tests for milling holes. Grouped from the original application suites.
//! Gate map: details in the individual test modules below.
//! app::commands
//! app::geometry::import::step
//! app::mcp
//! app::mcp::edit
//! app::operation
//! app::operation::bore_reach
//! app::operation::circle_fit
//! app::operation::generate
//! app::operation::hole_digest
//! app::operation::material
//! app::posting
//! app::project
//! motion::machining2d
//! motion::plunge_law

#[path = "milling_holes_cases_1/bore_core.rs"]
mod bore_core;
#[path = "milling_holes_cases_1/bore_cycle.rs"]
mod bore_cycle;
#[path = "milling_holes_cases_1/bore_facet_sagitta.rs"]
mod bore_facet_sagitta;
#[path = "milling_holes_cases_1/bore_helical.rs"]
mod bore_helical;
#[path = "milling_holes_cases_1/bore_pass_start.rs"]
mod bore_pass_start;
#[path = "milling_holes_cases_1/circular_pick.rs"]
mod circular_pick;
