## #10293 - Plasma Profile on a DXF keeps clear of every unpicked contour and open outline

**What was decided:**

1. **Keep-out for unpicked DXF contours (`KeepClearContour`):** `plasma_sketch::resolve_plan` now collects every unpicked closed chain and every unpicked open outline of every source DXF drawing and passes them to `camcraft_motion::plasma::plasma_profile_with_keepout`.
   - For a closed unpicked contour that strictly encloses a picked contour (for instance an unpicked window round a part), the forbidden region is the swept wall ribbon of its perimeter (`Region::sweep(..., r - tol)`) rather than its filled interior, so the part inside the window remains cuttable while pierces, leads, cuts and corner loops stay half of the kerf away from the window wall.
   - For every other closed unpicked contour (a neighbour part, or an unpicked island inside a hole), the forbidden region is its closed interior grown by `r - tol` (`Region::offset`), skipping exact duplicate overlays of the contour itself (`<= 0.001 mm`).
   - For an unpicked open outline, the forbidden region is the swept polyline ribbon `Region::sweep(&[pts], r - tol)`.
   - Both closed and open picked cuts are checked against their unpicked keep-out regions (`keep_clear::judge`), and room/edge/small-hole/kerf refusals name the blocking unpicked contour (`geo_label`).
2. **Rule dividing open outlines from marks and bend lines (`dxf_open_outline::is_open_outline`, shared need for `#10249`):**
   - An `OpenChain` sampled at chord tolerance `0.01 mm` is part of an **outline** when:
     1. it bends, curves, or folds back — any sampled point deviates perpendicularly from the infinite line through its endpoints `(a, b)` or extends past `[0, |b - a|]` by more than `0.01 mm` (covering open windows, L/U/C shapes, open arcs, and single-gap closed loops); or
     2. it is a single straight segment whose layer matches another `OpenChain` that is **not collinear** with `a..b` (`perp > 0.01 mm`), does **not cross** `a..b` in its interior (`segments_cross` is false), and has an endpoint within `1.0 mm` of `a` or `b` (covering multi-gap corner-split rectangles).
   - Otherwise it is treated as a standalone line that is no part of an outline (a single straight bend line, dimension witness line, dashed collinear tick, or crossed `+` centre mark) and keeps its rule of today.
3. **Scoped staleness salt (`stamp_10293`):** Only `PlasmaProfile` operations picking from a DXF profile that contains at least one unpicked closed contour or unpicked open outline are salted (`"plasma-unpicked-dxf-clear-10293"`), so paths saved before `#10293` read `OpStatus::Stale` and refuse to post while whole-drawing picks and drawings with only unpicked marks keep their existing stamps.
4. **Updated Plasma refusal and guide text:** `dxf_way_out::TOGETHER_PLASMA` and `operations-plasma.md` (and `refusals.md`) now accurately state that choosing a per-chain side on Plasma Profile keeps clear of every closed contour and open outline of the drawing, picked or not.

**Why:** Before this fix, `plasma_sketch` forwarded only picked chains to `motion::plasma`, so unpicked closed windows, open windows with a corner gap (which cannot take `Side::Auto`), and unpicked islands in holes were invisible during piercing, lead placement, corner loops and `kerf_law`. Dividing open chains at straightness (`0.01 mm`) plus non-collinear non-crossing endpoint adjacency (`1.0 mm`) blocks broken outlines without blocking perpendicular `+` centre marks or standalone bend lines.

**What was considered and dropped:**
- Treating every `OpenChain` as an obstacle was dropped because it would block cuts near or across standalone centre marks and bend lines and break existing layouts (`dxf_layouts`, `open_contours`).
- Treating all unpicked `ClosedChain`s uniformly as filled `Region::offset` polygons (like `contour_sketch_clear` when `encloses` is ignored for `Outside` cuts) was dropped because an unpicked window enclosing the picked part would cover the part itself.
- Recomputing `unpicked` geometry inside the global stamp hash was rejected in favour of a cheap structural predicate (`has_unpicked_obstacle`) plus a scoped constant salt matching the `#10214` / `#10184` pattern.

**Cost to change later:** The open-outline predicate lives in `crates/app/src/operation/dxf_open_outline.rs` behind one pure function `is_open_outline`, and `#10249` (`contour_sketch_clear`) can call it directly; changing the `1.0 mm` corner-gap limit or `0.01 mm` straightness tolerance is a one-line constant change there.
