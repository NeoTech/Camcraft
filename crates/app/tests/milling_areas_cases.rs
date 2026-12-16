//! CamCraft integration tests for milling areas. Grouped from the original application suites.
//! Gate map: details in the individual test modules below.
//! app::commands
//! app::mcp
//! app::operation
//! app::operation::generate
//! app::operation::material_source::standing_above
//! app::operation::picks
//! app::operation::tool_gate
//! app::pick::face
//! app::posting
//! app::project
//! motion::machining2d
//! motion::machining3d
//! sim::verify

#[path = "milling_areas_cases/face_blend.rs"]
mod face_blend;
#[path = "milling_areas_cases/face_holes.rs"]
mod face_holes;
#[path = "milling_areas_cases/face_origin.rs"]
mod face_origin;
#[path = "milling_areas_cases/face_pass_start.rs"]
mod face_pass_start;
#[path = "milling_areas_cases/pocket3d_stock_hull.rs"]
mod pocket3d_stock_hull;
#[path = "milling_areas_cases/pocket_overhead.rs"]
mod pocket_overhead;
#[path = "milling_areas_cases/slot_caps.rs"]
mod slot_caps;
#[path = "milling_areas_cases/slot_extension.rs"]
mod slot_extension;
#[path = "milling_areas_cases/slot_start_exit.rs"]
mod slot_start_exit;
#[path = "milling_areas_cases/slot_tool_fit.rs"]
mod slot_tool_fit;
