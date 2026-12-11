## #6548 - 2D Contour level link `Auto`: closed rings step down in place

**Decided.**
- A new level-link value `Auto` is the default for a new 2D Contour. Between the levels of a closed ring it stays down where the existing keep-down law proves the descent (`contour_link::plan_links`): the ring ends on its seam and plunges, ramps or arcs there to the next level, as the op's arm says. Where the proof fails it lifts to the clearance plane, as `Clearance` does.
- `Auto` is off for tabs, an overlap, control-side or wear compensation, a picked exit point, a path with more than one ring (a keep-down schedule cuts ring by ring, and the verify law convicts a shank or holder deep beside uncut stock), and a cut deeper than the tool's flutes (the stay-down proof does not model the shank and holder in the cut). In each case it reads as `Clearance`. Open runs, the "Do not touch" path and every other ladder keep their own links.
- An explicit `Clearance` keeps today's retract. Old suites that state `Clearance` stay unchanged.
- File word: `auto` (`level` of the `links` object). A file that states no link keeps `Clearance`, so an old project posts the same program. New operations write `"level": "auto"`, because the default of the file is still the old shape.
- The generators never see `Auto`: `generation_links` reads it as `Clearance` plus the runtime flag `Approach::stay_down_closed`. `Auto` is refused on any kind but 2D Contour and in the pass-link slot (`Links::validate`, `links_sane`).
- UI: one more word in the Contour's "Between levels" list. The "Between passes" list does not offer it. MCP and the project DTO accept `auto` (`LinkDto`).
- A scoped stamp salt (`contour-stay-down-closed-6548`) marks the `Auto` output. The link word is in the digest, so no stated link changes its stamp.

**Why.** The owner chose option B on the issue. The default retract is a lap of air on every level of a closed ring; a stated `Clearance` is still the user's choice and stays honoured.

**What the first level does.** Nothing changes. On the plate the Face covers only the part footprint, and the 2 mm stock rim beside the part stays at the raw top, so the first lap at Top Z cuts it. `remaining_top!` lowers the first level where the Face covers the whole reach (#5641).

**Dropped.**
- A flag with no new link value (the first version): it could not tell a stated `Clearance` from the default.
- Mapping "no stated link" to `Auto` for old files: it would change the posted program of every saved Contour. Recommended and chosen: old files keep `Clearance`.
- A new `Link` word for other kinds: `Auto` means nothing outside 2D Contour.

**Cost to change.** One enum word, one 30-line module, one salt, one UI list entry. Making `Auto` the file default later is a stamp salt and a file-version step.

**Safety.** The change posts different G-code for a new Contour (safety floor). The descent is the existing stay-down plunge, ramp or arc law with its guard and notes. A tool that is not centre-cutting ramps along the ring instead of plunging.
