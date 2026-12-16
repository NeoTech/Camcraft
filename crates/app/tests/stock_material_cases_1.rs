//! CamCraft integration tests for stock material. Grouped from the original application suites.
//! Gate map: details in the individual test modules below.
//! app::commands
//! app::commands::set_stock
//! app::commands::setup
//! app::commands::setup_delete
//! app::commands::update_model
//! app::fixture_carried
//! app::mcp
//! app::mesh_open
//! app::model_fidelity
//! app::operation
//! app::posting
//! app::project
//! app::rest::across
//! app::sketch
//! app::stock_fit
//! app::stock_follow
//! app::stock_sim
//! app::stock_sim_carry
//! camcraft_sim::stock_sim
//! sim::fixture_mesh
//! sim::fixture_mesh::column
//! sim::fixture_mesh::prism
//! sim::stock_sim
//! sim::stock_sim::carry

#[path = "stock_material_cases_1/carried_corner_rest.rs"]
mod carried_corner_rest;
#[path = "stock_material_cases_1/carried_fixture_guards.rs"]
mod carried_fixture_guards;
#[path = "stock_material_cases_1/carried_fixture_side_contact.rs"]
mod carried_fixture_side_contact;
#[path = "stock_material_cases_1/carried_fixture_side_exact.rs"]
mod carried_fixture_side_exact;
#[path = "stock_material_cases_1/carried_verify.rs"]
mod carried_verify;
#[path = "stock_material_cases_1/stock_axis.rs"]
mod stock_axis;
#[path = "stock_material_cases_1/stock_copy_hole.rs"]
mod stock_copy_hole;
