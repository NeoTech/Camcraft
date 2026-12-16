//! CamCraft integration tests for wire edm. Grouped from the original application suites.
//! Gate map: details in the individual test modules below.
//! app::commands::SelectPost
//! app::machine
//! app::posting
//! app::posting::agie
//! app::posting::aliases
//! app::project

#[path = "wire_edm_cases/sodick_alc400g.rs"]
mod sodick_alc400g;
#[path = "wire_edm_cases/wire_iso_decimal.rs"]
mod wire_iso_decimal;
#[path = "wire_edm_cases/wire_post_alias.rs"]
mod wire_post_alias;
