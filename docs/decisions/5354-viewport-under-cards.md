## #5354 - The 3D view renders under the workspace cards through an off-axis lens

**What was decided.** The 3D target covers the whole workspace ground (the
central panel, its margin included), and the workspace seam paints it under
the cards (`workspace/cards.rs`, through `PaneBody::ground`). The visible
view (the viewport pane's image, `State::viewport_rect`) keeps the exact
projection that it had alone. A clip-space lens (`egui_app/view_lens.rs`)
scales and shifts clip x and y, so that the view's NDC square lands at its
place in the ground. Depth and w stay as they were. The frustum only widens
under the cards.

- Picks, hover, the view cube, the overlays, the orbit centre and the fit
  read `viewport_rect` as before. A model point in the visible view shows on
  the same screen point as before (pinned by
  `view_lens::tests::the_lens_keeps_the_visible_view_where_it_was`).
- The pointer goes to what is on top. The ground is paint only. The
  viewport pane's image is the one widget that takes the view's pointer, in
  its own rect. A card takes the clicks in its own rect.
- The 6 pt gaps between the cards stay the dock's resize separators, and
  the panel margin takes no pointer. A click there is not a pick. The ground
  shows through them.
- The traced stock (the Deviate stock eye) is marched for the visible view
  only, as before, at its place in the target (`FrameGeom::origin`, one new
  uniform row in `trace/composite.wgsl`). Outside the visible view it
  discards. In the gaps the meshes show, the traced stock does not.
- `viewport_points` stays the visible view's size. The capture tools
  (`guide_images`, `review_1710_evidence`, `sim_turn_shots`) size their own
  target from it and draw as before. The windows size their target from
  `State::ground_rect` (`view_lens::target_points`). The lens is used only
  for a target whose aspect is that of the ground (2 % slack); a target made
  for the view alone keeps the plain projection.
- The gap is the resize hit area and draws nothing at rest (the separator's
  idle colour is clear); it draws in the hover and drag colours, so a resize
  stays visible. The viewport pane has no body fill and no body edge of its
  own (`Viewer::tab_style_override` and `clear_background`, only for the
  viewport tab): its 4 pt body margin shows the ground. Without this, the
  margin was a card-coloured strip with an edge line, and read as a separator
  bar beside the gap (mockup check, revD). The pane's tab bar is unchanged.

**Why.** The issue asks that a pick in the visible view picks the same
entity as before, and that the orbit centre and the fit stay on the visible
part. An off-axis frustum gives this without a change to any pick, hover,
fit or overlay code: only the drawing changes. A centred projection over
the whole ground would move the model under the cards on a fit, and change
each pick.

**Considered and dropped.**
- A centred projection over the whole ground, with `viewport_rect` set to
  the ground: the fit and the orbit centre would sit behind the cards.
- Transparent card bodies: the Properties and Browser pages must stay
  readable in both themes. The cards stay opaque, as in #5228.
- A pick under the gaps: the gaps are the resize separators of the dock.

**Cost to change later.** Small. The lens is one module. A later engine
(#5229) calls `workspace::ground_of` and `PaneBody::ground` in its own
`show`.

**Review fix: one lens decision for each frame.** The review of head
`bbaf36dff` found that the 3D frame and the viewport pane decided the lens
apart. A ground wider than the device's texture limit then got the plain
projection while the pane showed the lens crop, so a pick hit another
place than the one seen. Now `view_lens::settle` decides the lens one time,
right after the target is sized, from the rects that sized it. The 3D pass
(`frame_of`) and the pane's crop (`crop_of`) both read that one value
(`State::view_cut`). `view_pass::limit_extent` shrinks both sides by one
factor, so a clamped target keeps the ground's aspect and keeps the lens.
Dropped: a pane crop that tests the target's aspect on its own (two
decisions again), and the old clamp of each side alone (it changes the
aspect).
