//! CamCraft integration tests for turning. Grouped from the original application suites.
//! Gate map: details in the individual test modules below.
//! app::commands
//! app::machine
//! app::operation
//! app::posting
//! motion::multiaxis::axis
//! post::machine

#[path = "turning_cases/lathe_spindle_fit.rs"]
mod lathe_spindle_fit;
#[path = "turning_cases/lathe_spindle_keyed.rs"]
mod lathe_spindle_keyed;
#[path = "turning_cases/lathe_stroke.rs"]
mod lathe_stroke;
#[path = "turning_cases/lathe_thread_travel.rs"]
mod lathe_thread_travel;
