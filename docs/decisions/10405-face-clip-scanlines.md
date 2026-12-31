## #10405 - Clip rotated and non-rectangular Face scanlines to the region polygon

**What was decided.**
- Added exact per-row horizontal strip clipping (`strip_x_span` and `row_spans` in `crates/motion/src/machining2d/face_rows.rs`): for each row `y`, compute the exact `[min_x, max_x]` of `region`'s CCW outer loops inside `[y - r, y + r]` and set row endpoints to `[min_x - r, max_x + r]`. When `stepover_overrun > r` pushes an outer row outside `[lo.y - r, hi.y + r]`, probe at `y.clamp(lo.y, hi.y)` so the overrun row stays near the corner.
- Updated `face.rs`, `face_raster.rs`, `face_holes.rs`, `face_keep.rs`, and `face_flat.rs` to carry per-row spans:
  - When `blend_turns && !one_way`, adjacent blended reversal endpoints align to their outer `max`/`min` X so tangent G2/G3 semicircles keep exact radii.
  - Sharp diagonal serpentine steps check both bridged holes (`face_holes::step_clear`) and keep-outs (`face_keep::Level::step_clear`), lifting via `link` if obstructed.
  - `Raster::held` checks start/exit picks against each terminal row's own `(from, to)` endpoints rather than the full AABB's X span.
- Replaced PR `#9945`'s synthetic widened-AABB `verify_region` on stock-source Face ops with `VerifyContext::open_rim: bool` (default `false`; set only when `OpParams::Face` uses `SrcRef::Stock`), excusing CCW outer stock rims in `section.rs` law (b) when `model.is_none()` while keeping the unmodified real stock polygon for `Rest`, `ShankHit`, `RapidInStock`, interior holes (`!l.is_ccw()`), kept parts, and fixtures.

**Why.**
- Sweeping the unclipped rotated AABB on a `63.5 × 101.6 mm` stock at `direction_angle: 45°` sent the cutter ~53 mm into air past the corners (`165.7 mm` span, exceeding a Carvera Air's `200 mm` Y travel and adding ~55% air cutting).
- Computing exact `[min_x, max_x]` on `[y - r, y + r]` guarantees 100% coverage of every point in `region`, guarantees air plunges (`dist >= r` from `region`), and produces byte-identical `[lo.x - r, hi.x + r]` rows on axis-aligned `0°`/`90°` rectangles.
- `VerifyContext::open_rim` eliminates false wall gouges on clipped diagonal/overrun stock-source Face rows AND removes the synthetic bounding-box distortion of `Rest`/`ShankHit` noted in PR `#9945` review NIT 1.

**What was considered and dropped.**
- Keeping a widened AABB `verify_region` for stock-source Face: once diagonal scanlines are clipped shorter than the rotated AABB, corner rows fall inside the fake AABB's vertical edges and trigger false `Warning::Gouge` findings, while also distorting `ShankHit` sample points.
- Clipping only when `direction_angle != 0`: non-rectangular stock (e.g. round bar, L-shapes) at `0°` suffers from the same AABB air-cutting problem, and exact strip clipping handles both uniformly while leaving axis-aligned rectangles byte-identical.

**Cost to change later.**
- Low: `row_spans` is localized to `face_rows.rs`, and `VerifyContext::open_rim` defaults to `false` for every other operation kind.
