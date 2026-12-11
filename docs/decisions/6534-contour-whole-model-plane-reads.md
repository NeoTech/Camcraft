## #6534 - Whole-model 2D Contour: bounded plane reads in the depth ladder

**Decided.**
1. A whole-model ring that the part's XY hull already clears by the tool radius is "proven
   clear". The depth ladder still reads its planes (an unreadable plane still refuses, #3518),
   but it does no clearance test there. The tip plane of each level is read in full (section and
   overhead shadow). Its flank planes are an even sample of 16 across the window (ends
   included), read by section only, not the lowest 256 with a shadow union.
2. One contour generate has a plane work budget of 8,000,000 facet units, shared by every
   ladder call of the whole-model loops (`contour_finish_whole`, which makes its radial bands
   share one budget, `plan_whole` and the "Do not touch" whole-model loop hold a scope each). A full reading costs one unit per facet, a section-only reading one
   eighth. Measured on the 117k-facet plate: a full reading takes 0.35 to 0.84 s, a
   section-only one 0.065 s, so the budget is about 68 full readings (under 60 s) or about 545
   section-only ones (about 35 s). When it is spent, the next plane reads as unreadable with a
   named reason (the work budget), so the existing fail-closed path refuses the contour by name.
   Contours that do not use the whole-model loops make one ladder call per generate and have
   the whole budget to themselves.
3. The plane reading code moved to `contour_depth_planes.rs` (size rule); no behaviour change.

**Why.** On the public plate every level read 256 flank planes at 0.3 to 0.8 s each (Clipper
union of the overhead shadow), and the floor search can read more: over 30 minutes with no
message. The ring of an outside contour is clear of the part, so clearance tests at those
planes cannot change the result; only readability matters.

**Changed outcomes (by the table of plane states, proven ring).**
- Unreadable section at a sampled plane or at a tip plane: refuses, as before.
- Unreadable section at a flank plane that is not among the 16 sampled, on a mesh with more than
  16 flank heights in that window: refused before (the lowest 256 were read, also a sample); now
  generates. The ring is clear of the whole part, so no gouge is possible; an unreadable plane
  elsewhere does not change a path that stays outside the hull.
- `shadow_above` failure at a flank plane of a proven ring: refused before; now generates, for
  the same reason (the shadow can only add a veto, and the hull proof leaves nothing to veto).
  A shadow failure at a tip plane still refuses, because tip planes are read in full (pinned
  with a test-only injected shadow failure). The flank case has no pin: I did not find a part
  where only the shadow fails; it is kept a refusal where it is cheap and relaxed where
  the read count would otherwise cost minutes.
- Work budget spent: a named refusal. A walk that used more than the budget finished (slowly)
  before and now refuses.
- No emitted path changes for any input that still generates: a ring the hull clears had every
  level before, and has the same levels now.

**Dropped.**
- Skipping the plane reads for whole-model rings (as picked rings do): breaks the pinned law
  that an unreadable plane refuses (`contour_unreadable_section`).
- A direct triangle-distance index (#6452): a larger rewrite of the shadow law; the hull proof
  removes the need for the common case (outside contour of a convex outline). A concave
  outline on a dense mesh still takes the full walk, now under the budget.
- A wall-clock timeout: not deterministic; the budget counts work.
- A budget per ladder call: the whole-model loop calls the ladder once per band, so the bound
  was per call and not per generate.

**Cost to change.** Low. `MAX_PLANE_WORK`, `READ_ONLY_DIVISOR` and `PROVEN_FLANK_READS` are in
`contour_depth_planes.rs`.
