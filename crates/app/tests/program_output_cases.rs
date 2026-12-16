//! CamCraft integration tests for program output. Grouped from the original application suites.
//! Gate map: details in the individual test modules below.
//! app::commands
//! app::mcp
//! app::posting
//! app::posting::mounts
//! app::project
//! app::script
//! app::setup_post_options
//! post::dialect
//! post::dump
//! post::engine
//! post::js
//! post::post

#[path = "program_output_cases/post_script_options.rs"]
mod post_script_options;
#[path = "program_output_cases/post_serves_kind.rs"]
mod post_serves_kind;
#[path = "program_output_cases/post_serves_plasma.rs"]
mod post_serves_plasma;
#[path = "program_output_cases/post_spindle_rule_all.rs"]
mod post_spindle_rule_all;
#[path = "program_output_cases/post_unit_word.rs"]
mod post_unit_word;
#[path = "program_output_cases/program_comments.rs"]
mod program_comments;
#[path = "program_output_cases/program_info.rs"]
mod program_info;
