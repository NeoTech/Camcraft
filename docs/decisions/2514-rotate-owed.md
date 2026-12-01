## #2514 - Rotate ring drag: the follow-ups of the #2185 review

The issue lists seven items. Each one is fixed with a pinning test here, was
already fixed on `main`, or is recorded as not done.

1. **Press angle from the ring point.** `ring_hit` took the fallback angle
   from the index of the nearest segment in the projected point list. A ring
   point behind the camera drops out of that list, so the index was not an
   angle. Now each projected point keeps its own in-plane angle
   (`rings_px_phi`), and the press takes the middle of the nearest segment's
   two end-point angles (`ring_hit_phi`). `rings_px` (the paint) is unchanged
   in shape. Pinned by
   `the_press_angle_comes_from_the_ring_point_when_points_are_missing`.
   - Dropped: a ray cast through the nearest projected point onto the ring
     plane. That is the same plane intersection that failed, so it cannot be
     the fallback.
2. **End-on ring shows the grab cursor.** Already on `main`: 6523e02e7
   (`ring_enabled`, `edge_on_hint`). An end-on ring shows no grab cursor,
   its AccessKit node is disabled, and a press shows "Orbit the view to turn
   about X". The test
   `edge_on_ring_accessibility_is_disabled_while_the_visible_ring_stays_enabled`
   pins it. No change.
3. **A drag of a whole turn.** The release reduces the turn to a signed
   angle in (-180, 180] degrees (`net_turn`) before the minimum-turn check,
   and the command carries the reduced angle. A drag of 360 degrees is no
   history step, and a drag of 370 degrees is one step of +10 degrees. The
   readout during the drag still counts the whole turn (+360.0°), because it
   shows the drag. The typed angle uses the same reduction: "360" in the
   Rotate field gives the note "part not turned: 360 degrees is a whole
   number of turns" (a status, as for a zero angle) and no step. Pinned by
   `a_drag_of_one_whole_turn_adds_no_history_step`,
   `a_drag_past_one_whole_turn_turns_by_the_remainder`,
   `a_typed_whole_turn_is_a_note_and_no_history_step` and
   `net_turn_reduces_whole_turns_and_keeps_the_sign`.
   - Why the reduced angle and not the full one: a quaternion turned by 360
     degrees is the negated quaternion. It is the same pose, but its stored
     values differ. That makes a step with no visible change.
4. **Press centre and release centre.** The drag is cancelled when the
   part's shown centre leaves the press centre (more than 1e-6 mm) while the
   button is held, for example by Ctrl+Z or a script. The check runs at each
   motion and at the release. The status says "turn cancelled: <part> moved
   during the drag", and the release queues nothing. Pinned by
   `a_part_that_moves_mid_drag_cancels_the_turn`.
   - Dropped: a press centre carried in `TurnModelBy`. The preview turns the
     pose that the part had at each frame. After an undo, that pose is not
     the pose that the user started to turn, so a turn about the old centre
     would still be a surprise. A cancel is visible and has no history step.
   - A part that turns about its own centre while the drag is held keeps
     its centre. Then the preview and the release agree, and the drag stays.
5. **Rotate button node and test.** `main` already gives each bar button an
   AccessKit node (`viewport_bar.rs`, `WidgetInfo::labeled`, label "Rotate
   mode"). The new test
   `the_rotate_button_has_a_named_node_in_the_bar_and_toggles_the_rings`
   names the button by role and label, checks that the node covers the
   painted button inside the viewport, and clicks it.
   - The test is in `tests/body_turn/guards.rs`, not in `page_layout.rs`:
     the SolidCraft kit series (#4245) changes `page_layout.rs` and
     `tests.rs`, and this PR does not touch those files.
6. **`viewport_bar.rs` length.** Already on `main`: the file has 276 lines
   after the split into `viewport_bar_controls.rs` (0775d3e7d),
   `viewport_bar_glyphs.rs` (47626dccd) and `viewport_bar_text.rs`
   (62e34ec8d). No change.
7. **MCP verb to turn about the part centre (optional).** Not done in this
   PR. `move_model` with a computed placement stays the agent path. A verb
   needs the same `document_target` law in `crates/app`, which is a separate
   change with its own MCP tests. If the maintainer wants it, it is a new
   `area:mcp` issue.

Cost to change later: small. `net_turn` and `cancel_if_moved` are private
to `turn_drag.rs` and `viewport_bar_controls.rs`. A press centre in the
command can replace the cancel without a change to the project file.
