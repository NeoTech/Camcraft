## #5425 - The view cube in the kit look, with its labels printed on the faces

**Decided.**

1. **Labels as a mapped glyph mesh.** Each face label is laid out flat as an egui galley. Each glyph vertex of the galley's row meshes is then carried through the map from the label's box to the face's projected box. The map is bilinear in the four projected corners, and it is exact for the cube's orthographic parallelograms. The texel UVs are normalized by the font atlas size. The result is one `egui::Mesh` on the font texture (`viewcube_label.rs`). The label's box has the natural size of the word seen face-on. A word wider than 1.7 cube units shrinks to fit the face.
2. **Each face has a reading frame (right, up) where right x up is the outward normal.** So the print is never mirrored when seen from outside. The side faces read upright with Z up. TOP reads with BACK above it, and BOT reads with FRONT above it, as the plan views of a drawing do.
3. **Visibility.**
   - A face that points away draws no label.
   - A label also does not draw when it draws smaller than a copy of itself 5 px tall (`MIN_LABEL_PX`). This applies in height (across the reading direction) and in width (across its up).
   - The width rule came from the first screenshots. A side face turned nearly edge-on kept full height while its letters were squeezed into a smear.
   - This replaces the old cut at a fixed view angle (`-depth > 0.15`). A tilted face now shows its label foreshortened until it gets too small to read.
4. **Type.** The label uses the kit's semibold face (`solidcraft_ui_kit::type_face::semibold`) at the viewport's small size. When the kit's weight families are not installed, it falls back to the viewport font. So a missing font family is never a panic.
5. **Surfaces take the kit tokens.** `CubeInk`'s numeric greys (`face_base`, `face_span`, `hover_lift`, `button`) are gone. In their place:
   - The cube sits on a disc of `ink` (the kit panel) with a `border` rim, like the kit's navigation card in the revD mockups.
   - The faces shade between `ink_alt` (panel header) and `border`. The brighter of the two is the lit face on either ground.
   - A hovered face takes `selection_bg` (the kit's accent soft).
   - The nav ribbon is `ink` at alpha 235 with a `border` rim. Its buttons are `field_bg` and `field_hover`, the kit control fills.
6. **Inks stay the cube keys.** Edge, label, glyph, hint and marker inks stay the `cube_*`, `viewport_hint` and `marker_*` theme keys of #1120, byte for byte. A theme file that sets them still wins, and the built-in columns of `theme_files` do not change.

**Why.**
- Of the two ways that the brief named, the glyph-mesh map is the cleaner one. The galley rows already carry their tessellated glyph mesh, so the label needs no second tessellator and no tessellator options. One map moves every vertex, and the glyph shapes and UVs stay egui's own.
- The disc and the card ribbon are the kit's navigation surfaces. The revD corner shows this look: a panel-ink disc on the view ground.
- Changing the ink keys would have changed theme-file behaviour and the #1120 column pins. That is outside a restyle of the furniture.

**Dropped.**
- *Tessellating `Shape::Text` and moving its vertices.* It does the same thing through more API: a tessellator with the atlas size, the pixels per point and the options.
- *A fixed-size label that only rotates.* The issue asks for tilt and foreshortening.
- *The revD round axis compass in place of the cube.* The issue keeps the cube and its 26 snaps for CAM work.
- *A caption under the cube ("G54 · Top front right").* It is new behaviour (the view name and the work offset), and the compass slice of the revD plan owns it.

**Known limit.**
- The UVs are normalized with the atlas size at the time the label is laid out. When the font atlas grows later in the same frame, the label samples wrong texels for that one frame, and the next frame is correct. egui's own text does not share this limit: it normalizes the UVs at tessellation, at the end of the frame, when the atlas size is final.

**Cost to change.**
- The map and the reading frames are in one module of about 150 lines.
- The surface tokens are one function, `ground_ink::cube_ink_on`.

## Disc geometry (pre-review round)

- The disc is its own box (`Hud::disc`, 92 px, 24 px from the right and 16 px from the top), inside the unchanged pick footprint `CUBE_PX` (`Hud::cube`), so the pick law tests and the hud layout law pass untouched.
- The cube is centred on the disc, and its circumscribed circle is 0.8 of the disc radius, so no corner reaches the rim in any of the 26 snap views. `SNAP` is in cube units and stays; the edge band is about 3 px wide at this size.
- The disc has its own margins. `MARGIN` stays the ribbon's.
- The dark rim is the border token at a lower alpha (`DARK_RIM_ALPHA`), as the quiet rim of revD.
- Recommended and taken: no caption and no axis-colour dots in this PR (new behaviour, the compass slice owns them).
