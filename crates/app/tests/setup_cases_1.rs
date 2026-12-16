//! CamCraft integration tests for setup. Grouped from the original application suites.
//! Gate map: details in the individual test modules below.
//! app::commands
//! app::commands::setup
//! app::mcp
//! app::operation
//! app::operation::boundary_picks
//! app::operation::heights
//! app::operation::job
//! app::operation::material
//! app::operation::material_holes
//! app::operation::probe_op
//! app::operation::probe_pick
//! app::posting
//! app::project
//! app::setup
//! app::setup_align
//! app::setup_mount
//! app::setup_relative
//! app::stock_sim
//! app::stock_sim_breaks
//! sim::stock_sim

#[path = "setup_cases_1/setup_align_3d.rs"]
mod setup_align_3d;
#[path = "setup_cases_1/setup_align_chamfer.rs"]
mod setup_align_chamfer;
#[path = "setup_cases_1/setup_align_deburr.rs"]
mod setup_align_deburr;
#[path = "setup_cases_1/setup_align_hole_kinds.rs"]
mod setup_align_hole_kinds;
#[path = "setup_cases_1/setup_align_probe_kinds.rs"]
mod setup_align_probe_kinds;
#[path = "setup_cases_1/setup_carry.rs"]
mod setup_carry;
#[path = "setup_cases_1/setup_carry_credits.rs"]
mod setup_carry_credits;
#[path = "setup_cases_1/setup_creation_order.rs"]
mod setup_creation_order;
#[path = "setup_cases_1/setup_defines_wcs.rs"]
mod setup_defines_wcs;
#[path = "setup_cases_1/setup_delete_order.rs"]
mod setup_delete_order;
