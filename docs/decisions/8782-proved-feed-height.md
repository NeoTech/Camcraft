## #8782 - Path kernel: an entry goes down in rapid to a feed height only where the caller proved the column free

**What was decided.** The converter from a kernel plan to a toolpath
(`camcraft_motion::kernel_emit`, one shared stage) takes an optional proof
of the columns under the entries, `FreeColumns`, through a new entry point
`emit_levels_proved`. `emit_levels` and `emit_plan` are unchanged and pass
no proof.

- The proof is a function `floor_at(xy, r) -> Option<f64>`, the cutter
  radius `r` and a gap. The floor is the lowest setup Z that the tool tip
  may reach on the straight way down over `xy` with no part of the tool
  assembly touching the stock that is left after the earlier operations, a
  jaw or a clamp. It is read over the whole tool, never at the point alone:
  the highest obstacle under the cutter disc of radius `r` round `xy`, and
  under the shank's and the holder's own discs, each lowered by its height
  above the tip. The converter passes `r` to `floor_at` so that a recipe
  cannot read the floor at the point by accident; a cutter radius that is
  not a positive finite number is refused by name (`BAD_FOOTPRINT`). `r`
  must be the full radius of the tool that the plan was built for: the
  entry does not keep its tool, so the converter cannot check it, and a
  smaller `r` is a wrong proof. `None` means "not proved".
- With the proof, an entry goes from the height the tool comes in at (the
  clearance height, or the exit height of the level before when that is
  higher) straight down in rapid over its first point, to `floor + gap`, but never under that first
  point and never under the stock top. The first point is the first
  approach point (at or above the stock top) or, for an entry with no
  approach (`Entry::led` allows one), its first descent point, which may be
  deep; the stock top bound keeps that rapid out of the stock too. The rest
  of the way down is fed, the approach included: over a proved column the
  approach is never a rapid, even above the clearance height, so no rapid
  goes under `floor + gap`.
- A floor above the height the tool comes in at says that the column is
  blocked there: the lateral rapid over it would already touch. The entry
  is refused by name (`COLUMN_BLOCKED`) rather than written.
- Without the proof, with `None` or with a floor that is not a finite
  number, the descent is the one of `main`: fed from the height the tool
  comes in at. With a proved floor whose `floor + gap` is not under that
  height there is no rapid down, and the descent is fed from there. A gap that is not a positive
  finite number is refused by name (`BAD_FEED_GAP`).
- The move rule of the module doc changes in one place: a rapid along the
  tool axis may go down only in the descent of an entry, to that height.

**Why.** The issue asks for a rapid to a feed height only where the way down
is proved free of stock, jaws and clamps; the converter itself knows none
of these. The caller (a recipe) is the one that holds the stock model, the
rest stock and the fixtures, so the proof comes from the caller, and the
converter only applies it and keeps every rule it had. Without a proof the
output is byte for byte the output of `main`, so no operation's output
moves in this PR (no app output change, no stamp salt).

**Considered and dropped.**
- The stock top plus a fixed offset, as the old planner does
  (`Approach::plunge_height`, 2 mm): it checks no rest stock, no higher side
  of the stock and no jaw, which the issue's "Done means" names. Dropped.
- Building the proof inside the converter from the stock and the fixtures:
  the converter would need the stock model, the rest grid and the fixture
  boxes, a new dependency of a shared stage on the simulator. Dropped; the
  recipes that have them pass the floor.
- A rapid under the entry's first point (down to the floor plus the gap
  when that is under the approach): the approach is the proved air of the
  entry stage, and the moves under it belong to the entry. Dropped.
- A rapid under the stock top for an entry with no approach, into a column
  the caller proved: the module's rule keeps only proved steps under the
  stock top, and the rapid would then rest on the caller's floor alone.
  Dropped; it stops at the stock top and the descent is fed.
- A point floor `floor_at(xy)` with the footprint left to the doc: a recipe
  that reads the stock at the point puts the rapid inside the stock beside
  it (4 mm in the pre-review's case on a step). Dropped for the radius
  argument.

**Not done here (follow-ups).** No recipe passes a proof yet, so no
operation gets faster with this PR alone. V2 Pocket and V2 Adaptive can
pass a floor built from the simulated rest stock and the fixture boxes
(`finishing3d::StockCeiling::cylinder_at` and `fixture::cylinder_hits_box`
read the same things) in their own recipe PRs. The work that is left is
tracked in #8888: `links::relink`, the simulator's rapid checks, and the
recipes that pass a floor.

Before V2 Pocket passes a proof, `links::relink` (`pocket_v2_links.rs`)
must learn the rapid down: `Hop::at` takes a hop only when its descent has
no rapid, and `retract` and `keep_down` read the first descent move as the
plunge. With a proof as it stands, a Retract or Keep down link would be
left at the clearance plane with no note (safe, but not what the user
set). The simulator's rapid checks need the same look, with a rapid that
ends under the clearance plane over a proved column.

**Cost to change later.** Small: one optional argument of the converter.
A recipe that passes a wrong floor would make a rapid end in material, so
each recipe PR that passes one needs its own law test against its stock.
