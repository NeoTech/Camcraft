//! CamCraft integration tests for milling edges. Grouped from the original application suites.
//! Gate map: details in the individual test modules below.
//! app::commands
//! app::operation
//! app::posting
//! app::project
//! app::stock_sim
//! app::stock_sim_breaks
//! motion::machining2d
//! motion::machining2d::chamfer
//! sim::stock_sim

#[path = "milling_edges_cases_1/chamfer_minimum_radius.rs"]
mod chamfer_minimum_radius;
#[path = "milling_edges_cases_1/chamfer_modelled_edge.rs"]
mod chamfer_modelled_edge;
#[path = "milling_edges_cases_1/chamfer_partly_bevelled.rs"]
mod chamfer_partly_bevelled;
#[path = "milling_edges_cases_1/contour_arc_fit_wall.rs"]
mod contour_arc_fit_wall;
#[path = "milling_edges_cases_1/contour_dxf_profiles.rs"]
mod contour_dxf_profiles;
#[path = "milling_edges_cases_1/contour_dxf_sketch_mixed.rs"]
mod contour_dxf_sketch_mixed;
