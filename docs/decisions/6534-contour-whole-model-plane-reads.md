## #6534 - Whole-model 2D Contour: bounded plane reads in the depth ladder

**Decided.**
1. A whole-model ring that the part's XY hull already clears by the tool radius is "proven
   clear". The depth ladder still reads its planes (an unreadable plane still refuses, #3518),
   but it reads them by section only and does not test clearance there. Its flank planes are an
   even sample of 16 across the window (ends included), not the lowest 256.
2. One ladder call has a work budget of 100,000,000 facet-plane units (one unit = one facet
   scanned for one fresh plane reading). When it is spent, the next plane reads as unreadable
   with a named reason (the work budget), so the existing fail-closed path refuses the contour
   by name. It never hangs.
3. The plane reading code moved to `contour_depth_planes.rs` (size rule); no behaviour change.

**Why.** On the public plate (117k facets, 15,644 distinct vertex heights from modelled threads)
every level read 256 flank planes at 0.3 to 0.8 s each (Clipper union of the overhead shadow),
and the floor search can read more: over 30 minutes with no message. The ring of an outside
contour is clear of the part, so clearance tests at those planes cannot change the result; only
readability matters. Toolpaths of every case that finished before are unchanged: a ring the
hull clears was legal at every level before as well (the hull proof is stricter than the plane
test by its own 1e-5 mm margin).

**Dropped.**
- Skipping the plane reads for whole-model rings (as picked rings do): breaks the pinned law
  that an unreadable plane refuses (`contour_unreadable_section`).
- A direct triangle-distance index (#6452): a larger rewrite of the shadow law; the hull proof
  removes the need for the common case (outside contour of a convex outline). A concave
  outline on a dense mesh still takes the full walk, now under the budget.
- A wall-clock timeout: not deterministic; the budget counts work.

**Cost to change.** Low. The constants `MAX_PLANE_WORK` and `PROVEN_FLANK_READS` are in
`contour_depth_planes.rs`. A hull-clear whole-model ring no longer refuses for an unreadable
plane that is NOT among the 16 sampled flank planes of a level on a mesh with more than 16
flank heights; before, the lowest 256 were read (also a sample).
