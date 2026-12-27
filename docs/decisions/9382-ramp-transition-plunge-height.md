## #9382 - The rapid to a Ramp level transition of the 3D ladder

- **Choice:** the zig-zag of a Ramp level transition still starts on the floor of
  the level above. The rapid to it now stops at the plunge height over that floor
  (or at the travel plane, if that is lower), and a feed at the plunge feed takes
  the rest. Before, the rapid ended on the floor.
- **Why:** the ramp keeps its shape, so no ramp gets longer and no new crossing
  with the ramp of the level above can come from it (#6489). The retry from the
  plane above has the same shape already.
- **Dropped:** a start of the zig-zag at the plunge height over the floor, as a
  Ramp entry has. It makes each ramp longer, and it can cross the level above.
- **Scope:** 3D Pocket, Multi-Axis Rough and Rotary Offset run this ladder.
- **Stamp:** a salt of its own, for those three kinds with a Ramp transition.
  Their stored paths read Stale one time. Each other path keeps its stamp.
- **Cost to change later:** one line in `descent_retry.rs` and one new salt.
