## #10512 - Shared-frame analytic nesting for DXF `Side::Auto` across multiple drawings

**What was decided:**
- Added `camcraft_geometry::sketch_chains::nest_loops` (`crates/geometry/src/sketch_chains/combined.rs`) to compute outer-vs-hole nesting over already-chained closed loops placed into one shared 2D coordinate frame, without re-chaining primitives across drawings.
- Added `crates/app/src/operation/dxf_multi_nest.rs`, which runs whenever an operation references 2 or more distinct DXF profiles (`distinct_profiles` deduplicates via `BTreeSet` because `source_profiles` uses `Vec::dedup`).
  - Every closed chain (both picked and unpicked) of every referenced profile is transformed analytically (`Line`, `Arc`, `Circle`) by its `sketch::world_pose` (`tx`, `ty`, pure Z yaw).
  - Non-finite poses, tilted poses (`|qx|, |qy| > 1e-9` or non-unit quaternion), and profiles at different Z planes (`|tz - z0| > 1e-6`) are refused by name with an actionable way out.
  - Self-crossing, zero-area, crossing, touching, and identical overlapping loops across drawings are refused as ambiguous with the operation's `dxf_way_out` text.
  - An open/lost contour (`dxf_outline::unsure_role`) in any referenced drawing, or a skipped `HATCH` in any sibling drawing (`summary().hatches`), makes `Side::Auto` refuse conservatively rather than guessing a side.
- Wired `dxf_multi_nest` into `contour_sketch_pick::collect_chains`, `contour_sketch_pick::sketch_chain_infos_fresh`, and `laser_sketch::resolve` (picked multi-drawing selections). Single-drawing operations take the exact existing fast path.
- Merged `Walls` across drawings in `contour_sketch_clear.rs` when closed chains span 2+ drawings (with `own` keyed by `(entity, ChainId)`) so cross-drawing islands stay protected during lead-ins and links.
- Included `pose` in `sketch_memo::InfoKey` only when 2+ profiles are referenced, preserving the single-drawing frame-cost memo invariant while keeping multi-drawing `sketch_chain_infos` fresh after `MoveSketch`.
- Added stamp salt `b"dxf-auto-multi-drawing-10512"` in `dxf_outline::stamp_salt` scoped to operations referencing 2+ DXF profiles that read `Side::Auto` on at least one closed chain.

**Observed baseline on `main` (`a241d4b747`):**
- **2D Contour & 2D Chamfer:** `plate` (`X10..90 Y10..90`) + `bores` (`X50 Y50 R10`) in two drawings cut the hole on its **outside** with no question.
- **Plasma Profile:** `plasma_profile_with_overrides`'s internal `nest::contours` actually identified `parent: Some(1)` for the hole, but `plasma_sketch` passed `ContourOverride { role: Some(Outer) }` from per-drawing nesting, which overwrote the hole back to `Outer` (cutting outside with no small-hole rule).
- **Laser Profile:** Refused the job by reading (`"is an outline in the drawing, but the picks make it a hole"`). With `dxf_multi_nest`, both `plate` and `bores` agree between `dxf_multi_nest` and `nest::contours`, so Laser now cuts the hole inside first and the plate outside second.

**Why this instead of alternatives:**
- **Dropped: re-chaining all primitives with `sketch_chains::chain`.** Two separate drawings touching on the same layer name would fuse or branch into each other, and identical closed loops would be silently deduplicated instead of flagged as ambiguous.
- **Dropped: polygon-based nesting only in `camcraft-app`.** Reusing `crossing::search` and `nesting::containers` in `camcraft-geometry` keeps exact analytic line/arc/circle contact and containment checks with zero sampling error.
- **Dropped: combining cross-drawing `can_group_natural` in `contour_sketch.rs`.** Per-chain cutting already cuts `Inside` before `Outside` and avoids `ChainId` collisions in `can_group_natural`'s `HashSet<ChainId>` (which is keyed without `entity`).
- **Overlap note with open PR #10377 (#10159):** PR #10377 fixes unpicked closed frames inside one drawing. This change is built on `upstream/main` and covers cross-drawing nesting across multiple profiles; once both merge, #10377's `turned` check can run over the combined multi-drawing nesting set as well.

**Cost to change later:**
- Conservative sibling-drawing `HATCH` refusal (`summary().hatches`) refuses even a benign filled hatch inside a sibling drawing's closed outline; transforming sibling hatch boundaries into the shared frame to run `sketch_hatch` containment would narrow that refusal if needed.
- Cross-drawing `can_group_natural` could be enabled later by keying `ids` on `(entity, ChainId)`.
