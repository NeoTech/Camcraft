//! CamCraft integration tests for stock material. Grouped from the original application suites.
//! Gate map: details in the individual test modules below.
//! app::commands
//! app::commands::LocatePart
//! app::commands::MoveModel
//! app::geometry::import::stl
//! app::mcp
//! app::model
//! app::posting
//! app::posting_sim
//! app::project
//! app::setup_align
//! app::stock_export
//! app::stock_fit
//! app::stock_follow::sim_frame
//! app::stock_play
//! app::stock_sim
//! app::stock_sim::stock_grid
//! app::stock_source
//! app::stock_view
//! app::stock_view::field_view
//! camcraft_app::operation
//! camcraft_app::posting
//! sim::stock_sim
//! sim::stock_sim::iso

#[path = "stock_material_cases_2/stock_export.rs"]
mod stock_export;
#[path = "stock_material_cases_2/stock_fit_fixtures.rs"]
mod stock_fit_fixtures;
#[path = "stock_material_cases_2/stock_in_vise_sim.rs"]
mod stock_in_vise_sim;
#[path = "stock_material_cases_2/stock_play_stop.rs"]
mod stock_play_stop;
#[path = "stock_material_cases_2/stock_shape_stream.rs"]
mod stock_shape_stream;
#[path = "stock_material_cases_2/stock_source_verdict.rs"]
mod stock_source_verdict;
#[path = "stock_material_cases_2/stock_stamp.rs"]
mod stock_stamp;
#[path = "stock_material_cases_2/stock_view.rs"]
mod stock_view;
