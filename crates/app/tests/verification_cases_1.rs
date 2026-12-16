//! CamCraft integration tests for verification. Grouped from the original application suites.
//! Gate map: details in the individual test modules below.
//! app::model_fidelity
//! app::operation
//! app::operation::generate
//! app::operation::material
//! app::operation::material_source
//! app::posting
//! app::stock_sim
//! motion::plasma
//! post::dump
//! post::engine
//! sim::stock_sim
//! sim::verify
//! sim::verify::section

#[path = "verification_cases_1/coarse_contain.rs"]
mod coarse_contain;
#[path = "verification_cases_1/coarse_cross_drill.rs"]
mod coarse_cross_drill;
#[path = "verification_cases_1/coarse_probe_plasma.rs"]
mod coarse_probe_plasma;
#[path = "verification_cases_1/coarse_rims.rs"]
mod coarse_rims;
#[path = "verification_cases_1/probe_no_coolant.rs"]
mod probe_no_coolant;
#[path = "verification_cases_1/probe_only_sim.rs"]
mod probe_only_sim;
