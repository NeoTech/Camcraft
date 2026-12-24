## #8061 - the raster of a 3D Finish cuts the floor strips that its march stepped over

- **Decided.** After a raster line is marched and bridged, its open gaps are looked at a second time
  (`motion/finishing3d/raster_strips.rs`): one question to the pass's own ground every tolerance (0.01 mm at the
  finest). Where ground answers, the pass's own march runs from there, and the run is put between the pieces that
  stand. It is on for Parallel, Parallel - multi, Scallop, Steep and shallow, Ramp and Blend, for the start and exit
  picks and the boundary pass, and for 5-Axis Parallel, which rides the same raster.
- **Why.** After a run ends, the march's search stride doubles up to `4 * delta0 = 8 * sqrt(r * tolerance)`, 2.25 mm for
  a 3.175 mm ball at 0.05. Ground narrower than that can fall between two questions. A pocket 4.0 or 4.6 mm wide with
  72 degree walls kept its full 2 mm of stock, although the support law answers on its floor.
- **What does not move.** Each piece of the march stays, bit for bit: runs are only inserted. The links next to an
  inserted run are new, because it stands between two pieces that were linked before. A gap that the bridge law closed
  (#2431) is part of a piece and is not looked at.
- **No run for a hairline.** A run is laid only where the balls at the gap's two ends leave more than the tolerance on
  its ground. Neighbouring lines are not read, so a run can be laid where a neighbour already cut.
- **The raster window (#7666) stays exact**: the second look reads one line only. Its questions are not counted in the
  "ground samples refused" note.
- **With a start or exit pick, or a boundary pass**, only the gaps between two pieces are looked at. A pick reads the
  ends of the lines, and the boundary pass is held to them.
- **Cost.** At most one question per stride of open gap, and no stretch of a gap is marched twice. On a 90 mm rippled
  relief (0.4 mm mesh, stepover 0.3, tolerance 0.05) the raster itself goes from 74 s to 92 s and the whole generate
  with its verify from 363 s to 414 s of CPU. The new runs also take machine time: that job's estimate goes from 135 to
  155 minutes, because a rippled mesh has many small gaps and each run has its own plunge.
- **Known limit.** On a 50 mm relief with grooves, 589 of the 909 new runs took off less than the tolerance, because a
  neighbouring line had already cut there. To leave them out, a line must read its neighbours, and then the raster window
  must march those too. That is a separate change: #8126.
- **How "no cut below the model" is measured in the pins.** `deepest` (`raster_strips_tests.rs`) takes the ball's
  distance to the facets along every move that is not a rapid: feeds, plunges and links, at 0.1 mm steps.
  Rapids stay at the clearance plane and are not sampled.
- **What it does not do.** Ground beside a steep wall where the ball rests on the wall or on its rim still gets no
  raster sample (the 45 degree split, #36), and the raster patterns' rings still ride no opening (#5696). The other
  families on the same march (Radial, Spiral, Contour, Project, Flow) and Swarf are unchanged.
- **Dropped.** A smaller stride inside `march_curve`: it can change where a run is found and so its samples, and the
  spiral's pinned reading depends on the stride (`march_curve_blind`). A full drop-cutter against all facets: it
  reverses #36 and feeds down steep walls.
- **Stamp.** `stamp_8061` makes the caches of these patterns and of 5-Axis Parallel read Stale once.
- **Cost to change later.** Low: one file and one call per line.
