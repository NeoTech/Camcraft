//! CamCraft integration tests for rotary axes. Grouped from the original application suites.
//! Gate map: details in the individual test modules below.
//! app::commands
//! app::geometry
//! app::machine
//! app::mcp
//! app::model
//! app::operation
//! app::posting
//! app::project
//! app::schema
//! app::world
//! cl::cl
//! cl::frame
//! geometry::geometry::stock
//! motion::machining2d
//! post::machine
//! post::post
//! sim::verify
//! sim::verify::reach
//! sim::verify::sweep
//! sim::verify::tilt_band
//! tools::tools

#[path = "rotary_axes_cases_2/tilt.rs"]
mod tilt;
#[path = "rotary_axes_cases_2/tilt_a180.rs"]
mod tilt_a180;
#[path = "rotary_axes_cases_2/tilt_a180_routes.rs"]
mod tilt_a180_routes;
#[path = "rotary_axes_cases_2/tilt_band_dip.rs"]
mod tilt_band_dip;
#[path = "rotary_axes_cases_2/tilt_basis0_edited_file.rs"]
mod tilt_basis0_edited_file;
#[path = "rotary_axes_cases_2/tilt_heights.rs"]
mod tilt_heights;
