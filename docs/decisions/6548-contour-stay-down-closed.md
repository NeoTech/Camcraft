## #6548 - A closed contour ring steps down in place by default

**Decided.**
- A 2D Contour whose level link is the default `Clearance` steps its closed rings down in place between levels, where the existing keep-down law proves the descent (`contour_link::plan_links`). The ring ends on its own seam and plunges there to the next level. It no longer retracts to the clearance plane and rapids back.
- It applies only when no other choice refuses a keep-down link: no tabs, no overlap, no control-side or wear compensation, no picked exit point. Open runs, the "Do not touch" path and every other ladder are unchanged.
- The step is an `Approach::stay_down_closed` flag, set only for 2D Contour in `generation_links` and never saved. The stored link stays `Clearance`. A scoped stamp salt (`contour-stay-down-closed-6548`) makes the old caches of the affected contours read Stale once. No other stamp moves.
- The first level is NOT changed. On the plate the Face covers the part's footprint only. The 2 mm stock rim beside the part stays at the raw top, so the first lap at Top Z cuts it. `remaining_top!` already lowers the first level when the Face covers the whole reach (#5641). That case is pinned.

**Why.** The default link was the user's choice only on paper: nobody states it. A lap of air between levels costs time and shows a clearance retract on every level. The Circular op already does the same for a ramp entry (#1807).

**Dropped.**
- A new `Link::Auto` value: it adds an enum arm, a file word and a UI row for the same result.
- Changing the default of `Links` for Contour: old files cannot tell a stated `Clearance` from the default, so it would flip them silently and break the diff-only save.
- Lowering the first level to Top Z - stepdown on the plate: wrong, the rim is stock.

**Cost to change.** One flag, one 25-line module and the salt. A user who wants the clearance retract has the stated Retract link (the retract plane) or a Tab.

**Safety.** The change posts different G-code (safety floor). The descent uses the existing stay-down plunge, ramp or arc law, with its guard and its notes. A tool that is not centre-cutting ramps along the ring instead of plunging.
