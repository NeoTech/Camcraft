## #8172 - A 2D Contour on a model source takes a negative wall stock

**What was decided**

1. A 2D Contour on a model source (the whole model, a picked face, picked
   rings or picked open edges) accepts a negative `stock_to_leave`, as a
   drawn chain and the stock outline do since #7434. The by-name refusal
   of #7434 item 3 (at the command door and again at Generate) is removed.
   Minus the tool radius or less stays refused by name
   (`machining2d::wall_stock_refusal`), and so does a value that leaves the
   wall within the tolerance of the tool axis (item 6).
2. On a model source `stock_to_leave` is the **wall** allowance. The
   **floor** allowance of the same laws is `max(stock_to_leave, 0)`:
   - the depth ladder (`contour_depth::ladder_in`) keeps its wall
     clearance `r + leave - LEGAL_SLACK` and probes each floor, and
     places each floor level, at the clamped value;
   - the whole-model slices (`contour_whole_slice::next_region`, the hole
     check of `contour_whole::first_split`) read the material at or above
     `z - max(leave, 0)`;
   - an open edge of a part (`contour_run_side::open_run_ride`) proves its
     ride clear of the part beyond the run's own skin (item 5).
   At 0 or more every value is the one it was: no posted program moves.
3. The gouge check reads the wall and the floor apart. The section law (b)
   already took a negative leave off the radius only. The solid law (b2)
   granted the same depth at the tip as well, so an undersize wall bought
   a dive of that depth into a floor. A radial grant alone is not enough
   either: where the edge's profile is narrower than the full radius (a
   corner radius, a ball), the profile less the undersize shrinks to
   nothing above the tip once the undersize passes `r - corner radius`,
   and a dive under the axis reads as a radial bite smaller than the
   grant. So at an undersize `u` the solid law judges the cutting edge
   capped at `r - u` (the wall's distance from the axis) at the plain
   gouge tolerance, tip and flank (`verify::solid_hits_undersize`,
   `verify::undersize_edge`): where the profile is wider than `r - u` the
   cap is the wall; where it is narrower, the profile itself holds, the
   floor included. `min(rho, r - u) >= rho - u`, so every move the plain
   grant convicts, the cap convicts; at 0 or more the edge is unchanged.
   The shank and holder keep the plain grant, as before.
4. Kept and neighbour parts in the same setup keep #7434 item 5: they are
   judged at 0 or more.
5. On picked rings, faces or edges, the undersize cuts the picked wall
   only. The depth ladder reads one wall clearance, `r + leave`, for every
   wall the tool meets, and the gouge laws grant the undersize to every
   wall, so alone they would let it cut another wall of the part within
   the tool's reach, unseen. Main refused every negative stock on a model
   source, so here the tool keeps its full radius off all part material
   but the picked wall's skin (the material within the undersize, plus
   0.01 mm of flattening slack, of the picked rings and runs), or the
   operation is refused by name ("undersize wall: ... beyond the picked
   wall"):
   - at Generate, the whole path of a picked source on a part - rings,
     runs, leads, links, ramps and every finish band - holds the tool's
     column (radius r from the tip up) clear of the part's overhead
     section beyond that skin at every height it goes
     (`machining2d::undersize_pick_refusal`, called from
     `contour_sketch_open::undersize_pick`), whether or not the same pick
     at 0 mm has any rings;
   - an open edge's ride proves the same at each of its levels
     (`contour_undersize_reach::open_run_beyond_pick`).
   A deeper ring than at 0 that cuts nothing but the picked wall (the
   undersize opens room the pick lacks at 0) is cut. The whole-model source
   is not affected: every wall of its section is the source's.
6. A negative stock that leaves the wall within the tolerance of the tool
   axis - the larger of the operation's tolerance and the 0.01 mm gouge
   tolerance (`machining2d::UNDERSIZE_GOUGE_TOL`, the app's `GOUGE_TOL`) -
   is refused by name at the command door and at Generate, on every
   source (`machining2d::wall_stock_refusal`). There the capped edge of
   item 3 has no radius left beyond the tip tolerance, so the gouge check
   could not see a dive into a floor under the axis.
7. The experimental V2 contour planner (debug only, never posted) refuses
   a negative stock: its walls are not read against the part.
8. A scoped stamp salt (`stamp_8172`, the #3704 law) marks every operation
   whose wall allowance is negative as `Stale` once. A drawn-chain Contour
   at a negative stock could be saved with main. Its verify verdict can
   change (the capped edge convicts a floor dive that main let pass), and
   so can its status (a value within the tolerance of the radius is now
   refused). At a stock of 0 or more no law reads anything new, so those
   stamps do not move.

**Why**

The issue's shops cut an undersize wall on a solid model as often as on a
drawn profile; with the refusal they had to draw the chain again by hand.
The laws that refused it read one allowance for the wall and the floor,
and only the wall moves. Clamping the floor reads at 0 keeps every floor
where it is at 0 mm, and holding the solid law's tip to the tolerance
keeps a reported undersize from hiding a real floor gouge.

**Considered and dropped**

- Refuse a negative wall stock at or below `-(r - corner radius)` for a
  corner-radius tool: the capped edge is exact for every profile that
  never narrows upward, so the deep values a flat end mill takes are as
  safe for a bull nose, down to the tolerance bound of item 6.
- Judge the unpicked walls at 0 in the ladder and both gouge laws: they
  would have to tell the picked wall's facets from the rest. The skin
  test of item 5 reads the picked outline instead, and refuses.
- Only say it (a path note when the picked rings go deeper than at 0):
  a note does not stop a post, and a pick that is empty at 0 and an open
  edge said nothing at all.
- Keep a core column under the axis in the capped edge instead of item 6:
  it would judge a wall within the tolerance of the axis as a gouge; the
  refusal names the bound.
- A separate wall-allowance field in `ContourParams`: every model-source
  law already takes `stock_to_leave` as the wall; only the floor reads
  needed the clamp, at four places.
- Keep the solid law's isotropic grant and add a floor check of its own:
  the capped edge at the plain tolerance is that check, in the one sweep
  `hits_lo` already makes (its tip allowance of #4855).
- Refuse a negative value with a finish sequence on a model source: its
  bands stand at `leave + allowance` and the floor is read at the clamped
  operation value, the same law.

**Cost to change later**

Small. The clamps are local to the floor reads named above; a later
change that gives the floor its own allowance passes it in their place.

**Provenance**

Published CAM practice (a negative wall allowance, bounded so that the
tool radius plus the allowance stays above zero, with the floor kept).
No vendor text.
