//! CamCraft integration tests for milling edges. Grouped from the original application suites.
//! Gate map: details in the individual test modules below.
//! app::commands
//! app::mcp
//! app::operation
//! app::pick
//! app::posting
//! app::project
//! app::sketch_model
//! motion::finishing3d
//! motion::machining2d
//! sim::verify

#[path = "milling_edges_cases_2/contour_dxf_sketch_verify.rs"]
mod contour_dxf_sketch_verify;
#[path = "milling_edges_cases_2/contour_whole_step.rs"]
mod contour_whole_step;
#[path = "milling_edges_cases_2/corner_blend.rs"]
mod corner_blend;
#[path = "milling_edges_cases_2/deburr_cache_stamp.rs"]
mod deburr_cache_stamp;
#[path = "milling_edges_cases_2/deburr_chord_width.rs"]
mod deburr_chord_width;
#[path = "milling_edges_cases_2/deburr_links.rs"]
mod deburr_links;
#[path = "milling_edges_cases_2/deburr_unreachable.rs"]
mod deburr_unreachable;
