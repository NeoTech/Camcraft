//! CamCraft integration tests for mcp requests. Grouped from the original application suites.
//! Gate map: details in the individual test modules below.
//! app::commands
//! app::commands::fixture_turn
//! app::commands::import_model
//! app::commands::profile_fixture
//! app::mcp
//! app::mcp::align_tools
//! app::mcp::edit
//! app::mcp::features
//! app::mcp::fixture_profile_tools
//! app::mcp::fixture_turn_tools
//! app::mcp::job
//! app::mcp::modvise_tools
//! app::mcp::setup_tools
//! app::mcp::tools
//! app::pick
//! app::pick::align
//! app::posting
//! app::project
//! app::project::json
//! app::script
//! app::script::api
//! app::script::generate
//! camcraft_tools::holder_library

#[path = "mcp_requests_cases_2/mcp_enum_patch.rs"]
mod mcp_enum_patch;
#[path = "mcp_requests_cases_2/mcp_failed_state.rs"]
mod mcp_failed_state;
#[path = "mcp_requests_cases_2/mcp_fixture_profile.rs"]
mod mcp_fixture_profile;
#[path = "mcp_requests_cases_2/mcp_fixture_turn.rs"]
mod mcp_fixture_turn;
#[path = "mcp_requests_cases_2/mcp_generate.rs"]
mod mcp_generate;
#[path = "mcp_requests_cases_2/mcp_holder.rs"]
mod mcp_holder;
#[path = "mcp_requests_cases_2/mcp_lay_face.rs"]
mod mcp_lay_face;
#[path = "mcp_requests_cases_2/mcp_list_features_outside.rs"]
mod mcp_list_features_outside;
#[path = "mcp_requests_cases_2/mcp_machine_post.rs"]
mod mcp_machine_post;
#[path = "mcp_requests_cases_2/mcp_mod_vise.rs"]
mod mcp_mod_vise;
