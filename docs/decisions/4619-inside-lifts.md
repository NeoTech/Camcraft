## #4619 - Path kernel: the fig8 Inside start lifts no more than the old planner

Sub-PR of `side/path-kernel`. Kernel order stage and the law kit only. No
old planner change, and no operation switch changes its default.

**What was found** (a debug run of the order walk on the fig8 Inside case,
release, not kept in the code)

1. Of the 22 runs of one level, most carry a full-width stretch
   (`Heavy::EndsAt`). Such a closed ring had one start only: the end of
   its longest stretch (#4177 rule 3). The walk asks the link stage to
   prove a link to each start. For 14 of the 22 steps of each level it
   proved none (`UNCUT_STOCK`, `CUTS_PART`, `CROSSES_CUT` on the straight
   chord), so the link lifted: 14 lifts on each of the 3 levels, 42 in all.
   The old planner lifts 8 times on each level, 24 in all.
2. The entry stage substituted no entry. Of the 75 entries that it
   planned, 30 are the asked helix, 40 are cleared columns and 5 are arc
   leads (none of the last two needs a fallback). The kernel posts a helix
   as straight chords with no arc (`kernel_emit/pen.rs`). The law kit read
   each chord descent as a ramp, so it counted "ramp" entries for an asked
   helix with no fallback record: a false L4 break.

**What was decided**

1. **Second-choice starts.** A closed ring with a full-width stretch also
   gives its 8 vertices nearest the tool as second choices
   (`order/stage.rs`, `starts`). The walk's sort key is now
   `(late, other, second, far)`: on the chain of the last run, each first
   choice comes before a second choice, and the nearest start comes first.
   The walk takes a second choice only when the link stage proves a
   stay-down link to it and to no first choice before it in that order. If
   none is proved, the walk takes the first option (a first choice) and
   the link lifts with its reason, as before. On the first step (no tool
   position) the stretch end is still the one start.
   Why: the stretch end is a preference for the load, not a safety rule.
   A lift at the stretch end costs a retract, a rapid and an entry, often
   into material (a helix). A start at a proved vertex keeps the tool down
   over cut ground.
   The cost: on such a ring the stretch is not the last part of the ring,
   and the walk goes on from another tool position. The engagement
   readings go up where a second choice is taken:
   - fig8 Inside: `over` 10971 to 11388, `full` 912 to 1248 (the old
     planner: 528 and 51);
   - motion `k6_pocket` disc Outside: `full` 173 to 204;
   - motion `k6_pocket` dog bone Outside: `over` 310 to 707, `full` 103 to
     361, `leave` 2 to 10.
   A run with the second choices turned off showed where the new
   full-width samples are on the dog bone: in strips along the stock edge
   (y = +-20, x = +-35). After the second-choice start the walk takes rings
   in another order, and a ring runs before the cut that clears the strip
   outside it. Each of those rings is "ready" by the walk's rule (its
   neighbours within a tool diameter on the side the walk comes from are
   cut). So the cause is the readiness rule, not the second choice: it is
   follow-up work (#4679). L6 was already broken
   on each of these cases.
   Tried and dropped: a key `(late, second, other, after, far)` (each
   first choice of all the ready runs before a second choice, and of the
   second choices the one that leaves the least of its curve after the
   stretch end). It gave the same motion readings and 5 lifts on the K4
   island pocket, but 33 lifts on fig8 Inside (above the old 24).
   Dropped: a higher `PICK_TRIES` (the tries were not the limit; the stretch
   rings had one start each); a second choice only on the vertices outside
   the stretch (it does not change which links the proof accepts, and it
   adds a rule to the walk).
2. **The law kit reads a chord helix as a helix.** A descent of straight
   feeds whose XY points lie on one circle (within 0.001 mm) is a helix
   (`law_measure/entries.rs`, `on_one_circle`). A ramp on a line, or along
   a ring that is not a circle, stays a ramp. A ramp along a circular ring
   is a helix by its geometry, and the kit reads it so.
   Why: the kernel's chords are its helix (`ENTRY_CHORD_TOL`). An arc
   output for the helix would change the posted G-code of the kernel, and
   that is not the defect.
   Dropped: an arc output for the kernel helix (a post change, out of
   scope); a fallback record for an entry that is not substituted (it
   would be a false record).

**Readings** (fig8, EM-0800-4FL, Waterline, stepover 3, stepdown 10, Helix
entry, Pass start Inside, release)

```
old: lifts 24 named 0 re 24 | cross 0 leave 0 | entry air 0 hole 0 col 24 solid 3 (plunge 0 ramp 0 helix 3 rapid 0) | over 528 worst 180 full 51 | fallback 0 | breaks link L6
was: lifts 42 named 42 re 42 | cross 0 leave 0 | entry air 3 hole 0 col 24 solid 18 (plunge 0 ramp 18 helix 0 rapid 0) | over 10971 worst 180 full 912 | fallback 0 | breaks L4 L6
now: lifts 24 named 24 re 24 | cross 0 leave 0 | entry air 3 hole 0 col 6 solid 18 (plunge 0 ramp 0 helix 18 rapid 0) | over 11388 worst 180 full 1248 | fallback 0 | breaks L6
```

The K4 pin `k4_link_rule_holds_and_each_lift_is_named` (pathkernel
`laws`) reads 6 lifts on the pocket with an island, Auto and Inside (was
7); Outside stays 5. The other K4 cases stay at 0.

**Cost of a change later.** The second choice is one branch of `starts`
and one field of the walk's sort key. The circle test is one function of
the law kit.
