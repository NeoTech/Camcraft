## #8995 - The tabs of one depth band stand in the way of the next one

**Chosen.** A whole-model 2D Contour can cut one ring in two depth bands.
Where the lower band starts under the tab top, three rules apply now, in the
two emitters:

- A ring that a band above began has no lead at its tabbed levels, with the
  notes of #8369. Before, the first level of the lower band read as the first
  level of the ring, and the leads came back in stock of full height.
- Near a tab of a band above (nearer than the tool diameter) the lower band
  cuts only where that band cut too (`tab_above`).
- A ring that goes on in a lower band takes the tab windows that it has
  there. The "Do not touch" emitter lines the bands up too: it did not have
  the rule of #2562. If the windows of the two bands leave no cut, the ring
  stands whole under the tab top, with a `tabs:` note.

**Why.** The input of the issue cut 20 mm deep with an arc lead and 7 mm
with no lead, at a stepdown of 5 mm. The two depths have one cause: the lower
band did not know that tabs of the band above stand there. The rule uses the
posted cuts of the band above and needs no new parameter.

**Dropped.**
- To carry only the lead record from band to band: a ring has a different
  number in each band, and the 7 mm cut through the tab would stay.
- To refuse the operation: a safe path exists.
- To keep a full tool diameter off the tab below on the same wall also: with
  the second rule, a tab of 5 mm then stood 17 to 40 mm wide down to the
  bottom.
- To cut the standing tab in steps: it takes the tab away.

**Moved readings.** A whole-model 2D Contour with tabs and two or more depth
bands, with the band boundary under the tab top. A cache of a 2D Contour with
tabs that was made before reads Stale once (`stamp_8995`). The parameters do
not say if a plan has two bands.

**Not covered.** A ring that runs on only a part of the line of a lower ring
keeps the wider windows of #2562: it is safe, and the tab is wider than
asked. The leads and arc entries of whole levels in a lower band are not part
of this issue (rows 6 and 7 of the list on the issue).

**Cost to change later.** Low: `machining2d/tab_above.rs`, `tab_band.rs`, and
the test `entry_links/contour_band_tab_depth.rs`.
