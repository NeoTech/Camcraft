//! CamCraft integration tests for geometry inputs. Grouped from the original application suites.
//! Gate map: details in the individual test modules below.
//! app::commands
//! app::geometry
//! app::model
//! app::operation
//! app::posting
//! app::project
//! app::schema
//! app::setup_align
//! app::stock_sim
//! app::world
//! geometry::geometry::stock
//! motion::finishing3d
//! motion::machining2d
//! sim::stock_sim
//! tools::tools

#[path = "geometry_inputs_cases_1/edge_break_bound.rs"]
mod edge_break_bound;
#[path = "geometry_inputs_cases_1/edge_break_gate.rs"]
mod edge_break_gate;
#[path = "geometry_inputs_cases_1/edge_volume_bound.rs"]
mod edge_volume_bound;
#[path = "geometry_inputs_cases_1/heights.rs"]
mod heights;
#[path = "geometry_inputs_cases_1/heights_fixtures.rs"]
mod heights_fixtures;
#[path = "geometry_inputs_cases_1/heights_selection.rs"]
mod heights_selection;
