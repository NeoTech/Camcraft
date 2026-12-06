## #5534 - the shading rows move from the Display menu to the Settings Graphics page

**Decided (unattended, #5534):**
- The Performance / Quality presets, "Ground shadow" and "Ambient occlusion" are rows of the existing Graphics section of the Settings window (`settings_graphics::rows`, called from `settings_window::graphics`). No new "View" page: the section already holds line width and anti-aliasing, and a second graphics page would split one subject.
- The Display menu keeps Tools, Display mode (the drop-down in the Display pill menu), Look at and View options (grid, origin axes, projection). Its last separator and the `quality` function are gone, which frees about four rows at 1366 x 768.
- Nothing stored changes: the same `State` fields (`ground_shadow`, `ambient_occlusion`), the same presets (`QualityPreset`), the same `view.json` keys and defaults, and the same `persist_view` call after each change. An old file loads with the same values (pinned by a test that writes a file in the old shape).
- The presets are laid out as a "Preset" property row with the radios, the two switches as check rows. The two switches stay disabled in the wireframe modes and keep their values, with the same hover reason as before.
- The tests of the moved rows moved with them, to `tests/settings_graphics.rs`, so `tests.rs` stays inside its source-size budget.
- The "Reset to defaults" button of the Graphics section also applies the Performance preset (ground shadow and ambient occlusion off, which are the defaults), kept at once, so it covers the moved shading rows as well as line width, anti-aliasing and origin names. A single hand-changed switch is reset too. The button's hover text says so.

**Why:** these are settings that a user sets once, not per view (issue #5534, direction of the UI owners). The menu then holds what a user changes while working.

**Dropped:**
- A separate "View" settings page.
- Any change of the stored keys or of the preset contents.

**Cost to change later:** low. The rows are one function; moving them to another page changes one call.
