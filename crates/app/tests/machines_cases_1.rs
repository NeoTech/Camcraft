//! CamCraft integration tests for machines. Grouped from the original application suites.
//! Gate map: details in the individual test modules below.
//! app::commands
//! app::commands::load_machine
//! app::commands::setup_mount
//! app::machine
//! app::operation
//! app::posting
//! app::project
//! cl::moves
//! cl::plane
//! post::machine::draft
//! post::machine::fields
//! post::machine::library
//! post::machine::order
//! post::machine::store
//! post::machine::validate

#[path = "machines_cases_1/machine_arc_sweep.rs"]
mod machine_arc_sweep;
#[path = "machines_cases_1/machine_assign.rs"]
mod machine_assign;
#[path = "machines_cases_1/machine_edit.rs"]
mod machine_edit;
#[path = "machines_cases_1/machine_field_refusals.rs"]
mod machine_field_refusals;
#[path = "machines_cases_1/machine_key_order.rs"]
mod machine_key_order;
#[path = "machines_cases_1/machine_switch.rs"]
mod machine_switch;
