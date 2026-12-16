//! CamCraft integration tests for workholding. Grouped from the original application suites.
//! Gate map: details in the individual test modules below.
//! app::accessory
//! app::commands::accessory
//! app::commands::fixture
//! app::commands::fixture_plate
//! app::commands::insert_fixture
//! app::commands::locate
//! app::commands::move_model
//! app::commands::setup_align
//! app::fixture
//! app::fixture_clash
//! app::fixture_library
//! app::fixture_locate
//! app::mcp::features
//! app::mcp::fixture_tools
//! app::operation
//! app::pick::mate
//! app::plate
//! app::posting
//! app::project
//! app::stock_follow
//! sim::fixture
//! sim::verify

#[path = "workholding_cases_1/fixture_keys_lenient.rs"]
mod fixture_keys_lenient;
#[path = "workholding_cases_1/fixture_law_gaps.rs"]
mod fixture_law_gaps;
#[path = "workholding_cases_1/fixture_library.rs"]
mod fixture_library;
#[path = "workholding_cases_1/fixture_locate.rs"]
mod fixture_locate;
#[path = "workholding_cases_1/fixture_locate_stock.rs"]
mod fixture_locate_stock;
#[path = "workholding_cases_1/fixture_locate_stock_body.rs"]
mod fixture_locate_stock_body;
#[path = "workholding_cases_1/fixture_locate_stock_cylinder.rs"]
mod fixture_locate_stock_cylinder;
#[path = "workholding_cases_1/fixture_mesh.rs"]
mod fixture_mesh;
#[path = "workholding_cases_1/fixture_mesh_posed.rs"]
mod fixture_mesh_posed;
#[path = "workholding_cases_1/fixture_plate.rs"]
mod fixture_plate;
