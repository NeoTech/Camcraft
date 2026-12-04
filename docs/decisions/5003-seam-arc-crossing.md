## #5003 - The arc-fit crossing check of the kernel emitter repeats

**Decided.** `emit_levels_fitted` repeats its crossing check (#4648) on
each new emission. Each round adds the cuts whose arc is in a crossing
pair to the cuts that keep their chords. The rounds stop when no new cut
is added. The count of rounds is at most the count of cuts plus one.

**Why.** The check ran one time. On the T at load 0.25 and the E at load
0.30 (tool radius 4, stepover 2, Offset rings), round 1 found that the
spiral cut (cut 0) crossed, so the spiral kept its chords. The spiral
chords then crossed the fitted arc of the wall ring (cut 1) at the wall
seam, where the last revolution comes onto the corner fillet at about
0.004 from the wall ring. Nothing read the second emission, so the
Crossing warning held the post. With the repeat, round 2 gives the wall
ring its chords, and round 3 finds no crossing (read on b21970b21).

**Dropped.**

- A change of the seam choice in `crates/pathkernel/src/load/spiral_walk.rs`.
  The last revolution comes close to the wall ring by design (a constant
  load spiral). Any seam on a fillet has the same near-touch. Open PR
  #4992 also changes the spiral files.
- No arc fit only over the stretch near the seam. That needs a new rule
  for which stretch, and the repeat check already covers the class: any
  cut whose arc crosses the chords of a cut that a round has changed.
- A change of the verifier (`crates/sim/src/verify/crossing.rs`). It is a
  safety check, and the issue keeps it.

**Cost.** In these two cases the wall ring keeps its chords, so the
posted program has more G1 lines on that level (T: 1613 -> 1642 moves,
E: 1878 -> 1937). A later finer rule (chords only over the near stretch)
can bring the arcs back without a change to the guard.
