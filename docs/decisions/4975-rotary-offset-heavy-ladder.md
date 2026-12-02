## #4975 - Rotary Offset: the radial leave shifts the lattice, never a plane onto the stock skin

**What was decided.** The five heavy tests that #4837 left red were read
level by level against the new ladder.

- The 5.0 level of the r7 bar and the 5.2 level of the r6.2 bar are gone.
  That is correct: with the 0.5 radial leave they would cut the r5 neck
  bare. The tests now expect 6.5, 6.0, 5.5 (r7 bar) and 5.7 (r6.2 bar),
  and they assert that no level cuts at 5.0 or 5.2.
- The 1 mm window's levels moved from 6.0 and 5.0 to 6.5 and 5.5. That is
  correct: the 0.5 leave shifts its lattice half a step. The tests read
  that lattice with a new fixture reader, `read_levels_on`, which keeps
  the measuring stock on the r7 skin.
- The new first level at the stock skin (7.0 on the r7 bar, 6.2 on the
  r6.2 bar) is not correct. Its tool tip stands on the stock skin, so it
  cuts air (the reader measures 0.0 % D over 7406 moves on the r7 bar).
  #2004 forbids that level. The cause: `q.top_z = rho_ref + leave` puts
  the first plane `top - stepdown` on the skin when the leave is a whole
  number of stepdowns (0.5 on 0.5 here).

The fix: the ladder's top is `rho_ref + lattice_lift(leave, stepdown)`,
the leave less its whole stepdowns. The lattice keeps the leave's offset,
so every plane under the skin is the plane that #4620 asked for. Only the
planes at or over the skin go. A leave under one stepdown (all the #4620
pins: 0.1 on 0.5, 0.3 on 1.0, 0.5 on 1.0 and 2.0) gives the same ladder as
before, byte for byte. The rapids follow the new top, as before.

**Considered and dropped.**

- Update the tests to expect the skin level. Dropped: it accepts an air
  pass that #2004 removed, and the rings program would keep 1364 moves of
  air.
- Pass the stock top to the ladder (`cut_levels_under`). Dropped: the wrap
  runs `pocket3d_air_split`, which takes no stock top, and the change
  would reach every 3-D Pocket caller.
- Stack on PR #4379, which also edits the `q.top_z` line. Dropped: that PR
  is `needs-rework` and already conflicts with `main` on the same lines
  (it predates #4620). A `P2` fix for a red `main` must not wait on it.

**Cost to change later.** Low. One function (`lattice_lift`) and one line
in `develop_about`. The rings golden (`GOLDEN_RINGS`) re-pins if the
ladder moves again.
