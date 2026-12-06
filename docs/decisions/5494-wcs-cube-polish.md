## #5494 - WCS page: disabled turns state why, Flip rows look like buttons

**What was decided.** A disabled quarter turn keeps its hover reason and also
gets it as the accessible description (not the name, so "Turn X+" stays the
button name). The Flip rows use `Button::new(..).selected(on)` in place of
`Button::selectable`, so an unlit flip draws the same frame as the other page
buttons.

**Why.** A disabled control must say why, also to a screen reader; one button
style on the page.

**Dropped.** Renaming the button to include the reason.

**Cost to change.** Low: two call sites in the WCS page, no stored data.

## #5495 - View cube: upright TOP label and a caption

**What was decided.**

- TOP label reading frame: right = -X, up = -Y (FRONT above). It is upright
  from the default eye. The frame is static, so the #5434 behaviour (printed on
  the face, turns with the cube, no back-face label, pick law and 26 snaps) is
  unchanged.
- Caption under the disc: "<WCS word> · <view>". The view is named by the
  eye side(s) with a 0.35 component threshold, vertical first ("Top back
  right"). Ink is the viewport hint ink (theme token). A caption wider than the
  room (a long extended-offset name) is cut with "…" at the WCS part; if
  "… · view" still does not fit, the WCS part is dropped and the view shows
  alone; the view is cut only when it does not fit alone.
- The default camera (`camera.rs`, yaw 0.9, pitch 0.5) sits at +X +Y +Z. The
  cube's own FRONT face is -Y (a click on it puts the eye at -Y). So the caption
  of the default view truthfully reads "Top back right", where the revD mockup
  shows "Top front right". Whether the default camera should move to -Y is a
  separate issue; it is not changed here.

**Why.** The caption must be true to the camera and to the cube's own faces.

**Dropped.** A per-frame roll that keeps TOP upright from any view (the label
would stop turning with the cube). Flipping the default camera in this PR (it
changes the TOP frame and the snapshots again).

**Cost to change.** Low: `READ[0]` in `viewcube_label.rs` for the TOP frame,
`SIDE` and the side words in `viewcube_caption.rs` for the caption.
