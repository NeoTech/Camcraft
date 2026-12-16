//! CamCraft integration tests for workholding. Grouped from the original application suites.
//! Gate map: details in the individual test modules below.
//! app::commands::accessory
//! app::commands::builtin_vise
//! app::commands::delete_entity
//! app::commands::fixture
//! app::commands::fixture_move
//! app::commands::fixture_plate
//! app::commands::fixture_turn
//! app::commands::import_fixture
//! app::commands::import_model
//! app::commands::insert_fixture
//! app::commands::locate
//! app::commands::mod_vise
//! app::commands::profile_fixture
//! app::commands::update_model
//! app::fixture
//! app::fixture_clash
//! app::fixture_library
//! app::fixture_profile
//! app::fixture_struck
//! app::fixture_view
//! app::mcp
//! app::operation
//! app::plate::detect
//! app::plate::grid
//! app::plate::mount
//! app::posting
//! app::project
//! app::vise_fit
//! geometry::profile_mesh
//! sim::fixture
//! sim::verify

#[path = "workholding_cases_2/fixture_plate_detect.rs"]
mod fixture_plate_detect;
#[path = "workholding_cases_2/fixture_plate_followups.rs"]
mod fixture_plate_followups;
#[path = "workholding_cases_2/fixture_plate_riders.rs"]
mod fixture_plate_riders;
#[path = "workholding_cases_2/fixture_profile_collision.rs"]
mod fixture_profile_collision;
#[path = "workholding_cases_2/fixture_profiles.rs"]
mod fixture_profiles;
#[path = "workholding_cases_2/fixture_route.rs"]
mod fixture_route;
#[path = "workholding_cases_2/fixture_step_library.rs"]
mod fixture_step_library;
#[path = "workholding_cases_2/fixture_turn.rs"]
mod fixture_turn;
#[path = "workholding_cases_2/fixture_ux.rs"]
mod fixture_ux;
#[path = "workholding_cases_2/vise_needs_stock.rs"]
mod vise_needs_stock;
