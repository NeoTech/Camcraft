//! CamCraft integration tests for machines. Grouped from the original application suites.
//! Gate map: details in the individual test modules below.
//! app::machine
//! app::posting
//! post::machine
//! post::post

#[path = "machines_cases_2/sinumerik_safe_retract.rs"]
mod sinumerik_safe_retract;
#[path = "machines_cases_2/tormach_lathes.rs"]
mod tormach_lathes;
#[path = "machines_cases_2/tormach_program_end.rs"]
mod tormach_program_end;
#[path = "machines_cases_2/tormach_routers.rs"]
mod tormach_routers;
#[path = "machines_cases_2/tormach_safe_retract.rs"]
mod tormach_safe_retract;
#[path = "machines_cases_2/tormach_toolchange_lift.rs"]
mod tormach_toolchange_lift;
#[path = "machines_cases_2/tormach_wrapped_a.rs"]
mod tormach_wrapped_a;
