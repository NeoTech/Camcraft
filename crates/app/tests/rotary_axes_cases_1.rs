//! CamCraft integration tests for rotary axes. Grouped from the original application suites.
//! Gate map: details in the individual test modules below.
//! app::accessory
//! app::commands
//! app::commands::setup
//! app::posting
//! app::posting::swing_standing
//! app::project
//! app::rotary_stack
//! camcraft_post::post
//! post::rotary_cap

#[path = "rotary_axes_cases_1/index_swing_horizontal.rs"]
mod index_swing_horizontal;
#[path = "rotary_axes_cases_1/index_swing_offset_line.rs"]
mod index_swing_offset_line;
#[path = "rotary_axes_cases_1/rotary_feed_cap.rs"]
mod rotary_feed_cap;
#[path = "rotary_axes_cases_1/rotary_subplate.rs"]
mod rotary_subplate;
#[path = "rotary_axes_cases_1/rotary_subplate_standing.rs"]
mod rotary_subplate_standing;
