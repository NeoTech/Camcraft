## #1449 - 3D Pocket: pre-drilled entry on the plain ladder (fifth slice)

**What was decided.** The 3D Pocket reads `links.approach.predrilled`. On
its plain ladder (no offset shells, no rest roughing, no Trochoidal
method, no "Do not touch" items, no start or exit points) each level is
entered by a straight plunge down a hole that a Drill operation ahead in
the same setup made, when the hole is proved.

- The proof is the proof of the 2D Pocket, not a copy:
  `operation::predrilled_entry::proved_holes`. The drill is at least the
  tool diameter plus 0.1 mm a side. The stock grid of the program ahead
  holds no material over the tool disc plus that clearance, down to the
  depth that the hole counts to. The drill point cone counts only where
  it is wider than the disc.
- At each level the ladder asks three more things of a hole
  (`machining3d::predrilled::seat`):
  1. the hole is open to the plane of the level;
  2. the centre of the hole is inside the cutter-centre area of the
     level, read before the re-machining mask;
  3. the plan, seated on the hole by the re-seat of the 2D Pocket, is
     reached from the hole by one chord inside that area that crosses no
     planned pass.
- A level that fails one check keeps the asked entry and says why.
- The kind gate opens for the 3D Pocket. Its refusal text now names the
  2D Pocket and the 3D Pocket.

**Why.**

- The maintainer asked for full-depth entries down start holes on the
  roughing operations (#1449). The 2D Pocket had them; the 3D Pocket
  bored a helix at each level.
- An unproved hole is never air. Each case that the slice does not prove
  falls back to the asked entry. No case plunges on the word of the
  drill alone.
- The area before the mask is the correct proof area. The mask keeps
  only the centres whose disc meets standing stock, so it drops the
  centre of the hole (the hole is air). The area before the mask is
  where the tool is clear of the part at the level and, by the superset
  law of the ladder, at each plane above it.
- The descent is the existing plunge arm (`descent::feed_down`) at the
  hole, then one feed on the plane. It does not use the dive link of the
  plunge arm: that link is judged against the masked area and would make
  a second dive at the pass start.

**Considered and dropped.**

- *A fan of closed rings out of the hole.* Dropped. Each plan of the
  ladder (Waterline, Offset rings, Zigzag) is one chained open pass. The
  re-seat of the 2D Pocket splits it at the point nearest the hole. The
  head is entered again on the split point, a column that the path has
  cut by then, so the restart law of the ladder posts a straight plunge.
  The measured paths have no helix and no ramp.
- *Holes on the levels that the HSM plan spirals (Adaptive strategy).*
  Not in this slice. That plan grows from its own entry bore. PR #5423
  adds the seated planner for the 2D Adaptive; this slice does not
  depend on unmerged code. Such a level keeps the asked entry with a
  named note (`PREDRILLED_HSM`). Owed on #1449 after #5423 merges.
- *The other ladders.* The offset shells, rest roughing, the Trochoidal
  method, "Do not touch" items and the start or exit points keep their
  entry. The path names the first one that runs. Their proofs are
  different (a lifted vertex, a rest target, keep-out areas, the seam of
  the picks).
- *A tool that is not centre-cutting.* Not served, as on the 2D Pocket:
  the plunge law reads only the cuts of the same path. Named note.
- *Pass starts at Inside / Outside.* Not served: the user's pass order
  and a plan seated on the hole disagree. Named note.
- *Multi-Axis Roughing.* Stays behind the kind gate (refused by name).
  Its tool is a ball nose and its ladder is wrapped by the tilt stamp.
- *A hole list in `Pocket3DParams`.* Dropped: the struct is `Copy`. The
  holes are one more argument of the ladder, as the picks are.

**What it would cost to change later.**

- Low for a new ladder variant: pass the holes to `ladder` from that
  entry function and remove its name from the `unread` list in the
  Pocket3D arm of `operation::generate`.
- Low for the HSM levels once a seated planner is on `main`: seat the
  plan in `predrilled::seat` and remove the `PREDRILLED_HSM` branch.
- The refusal text of the kind gate is pinned by
  `crates/app/tests/predrilled_entry.rs`. PR #5412 (Slot) and PR #5423
  (2D Adaptive) change the same lines: `types/sane.rs`, `job.rs` and that
  test. The merge is the union of the kinds.
