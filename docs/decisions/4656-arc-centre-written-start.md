## #4656 - Arc centre words are fitted to the written start and end (#4353, #4517)

**What was decided.** One prelude helper, `arcCentreFit` (`crates/post/src/post/arc_fit.rs`),
gives the in-plane centre increments of a centre-format arc. Four posts use it:
`wire-iso.cps`, `tormach.cps`, `tormach-lathe.cps` and `linuxcnc.cps`.

1. Each increment is the centre minus the written (rounded) start, rounded once.
2. The helper reads the start radius and the end radius from the written words, as the control does.
3. If the two radii differ by more than the control's limit, the centre moves by whole output
   steps (two at most on each axis) to the nearest written centre that is inside the limit.
4. If no such centre exists, the post refuses the arc by name and writes no arc block.

The limits: 0.002 mm (G21) and 0.0002 in (G20) for the Tormach and LinuxCNC posts, 0.002 mm in
each unit for the wire ISO post. The wire ISO post writes inch words with 5 decimals (#4353).

**Why.**
- The control adds I J K to the start that the program wrote. An increment from the unrounded
  start moves the control's centre by the rounding of the start.
- The written start alone does not close the class. The stream is on a 1 µm lattice. In `G21`
  the written start is the stream's start, and the radii of a stream arc can differ by up to
  about 2.8 µm. A check on the written words, with a move of the centre, closes each case.
- A centre move of two output steps is at most 0.003 mm (mm) or 0.0003 in. It is below the
  tolerance of the toolpath. A larger move could hide a wrong arc, so the post refuses instead.
- The helper accepts a gap of 99.9 % of the limit. Float noise then cannot put a written arc
  outside the limit of the control.
- The same fitted increments go to the #3474 same-angle guard (`fit.inc`), so the guard reads
  the centre that the block states.

**Considered and dropped.**
- *Only compute I J K from the written start.* It changes nothing in `G21` (the pin
  `tormach mm` stays red at 0.002307 mm). Dropped.
- *Always write the centre with the least radius difference.* It changes the centre words of
  almost each inch arc for no benefit to the control. Dropped: the centre moves only when the
  nominal words are outside the limit.
- *Split the arc or post it as R words.* `useRadiusArcs` exists as an option. A change of the
  default block form is a larger change of posted output. Dropped.
- *Use the wide LinuxCNC limit (0.5 mm, or 0.005 mm and 0.1 % of the radius) for
  `linuxcnc.cps`.* The issue states the PathPilot limit for the class. The tight limit is inside
  the wide limit, so an arc that passes it passes the two. Dropped.
- *The other posts that write I J K the same way (Fanuc family, grbl, Mach).* Not in the
  bundle. They can call the same helper with their own limit. Not changed here.
- *The helper in each `.cps` file.* Four copies. Dropped for the prelude, next to `arcFate`.

**Cost to change later.** The limit, the output step and the search width are arguments or one
constant of `arcCentreFit`. A post changes its limit in its own call. The wire ISO inch format
is one line (`fu`).
