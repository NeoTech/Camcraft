//! CamCraft integration tests for coordinates. Grouped from the original application suites.
//! Gate map: details in the individual test modules below.
//! app::commands
//! app::operation
//! app::pick::align
//! app::pick::axis
//! app::pick::plane
//! app::pick::points
//! app::pick::roles
//! app::posting
//! app::project
//! app::setup
//! app::setup_offsets
//! app::setup_relative
//! app::setup_sheet
//! app::setup_turn
//! app::setup_wcs_tilt

#[path = "coordinates_cases/align_axes.rs"]
mod align_axes;
#[path = "coordinates_cases/align_axes_reapply.rs"]
mod align_axes_reapply;
#[path = "coordinates_cases/align_compose.rs"]
mod align_compose;
#[path = "coordinates_cases/wcs_align.rs"]
mod wcs_align;
#[path = "coordinates_cases/wcs_index.rs"]
mod wcs_index;
#[path = "coordinates_cases/wcs_roles.rs"]
mod wcs_roles;
#[path = "coordinates_cases/wcs_tilt.rs"]
mod wcs_tilt;
#[path = "coordinates_cases/wcs_view_pose.rs"]
mod wcs_view_pose;
