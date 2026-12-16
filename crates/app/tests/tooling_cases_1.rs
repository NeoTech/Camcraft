//! CamCraft integration tests for tooling. Grouped from the original application suites.
//! Gate map: details in the individual test modules below.
//! app::commands
//! app::fixture
//! app::operation
//! app::operation::body_judged
//! app::operation::generate
//! app::operation::tool_gate
//! app::pick
//! app::posting
//! app::project
//! app::schema
//! app::sim_tool_body
//! app::tool_body
//! app::tool_body_view
//! app::tool_library
//! sim::fixture
//! sim::verify
//! sim::verify::body_bands
//! sim::verify::probe
//! sim::verify::reach
//! sim::verify::sweep
//! tools::tools

#[path = "tooling_cases_1/tool_after_state.rs"]
mod tool_after_state;
#[path = "tooling_cases_1/tool_body.rs"]
mod tool_body;
#[path = "tooling_cases_1/tool_body_bands.rs"]
mod tool_body_bands;
#[path = "tooling_cases_1/tool_body_drill_probe.rs"]
mod tool_body_drill_probe;
#[path = "tooling_cases_1/tool_body_judged.rs"]
mod tool_body_judged;
#[path = "tooling_cases_1/tool_body_view.rs"]
mod tool_body_view;
#[path = "tooling_cases_1/tool_catalog_fields.rs"]
mod tool_catalog_fields;
