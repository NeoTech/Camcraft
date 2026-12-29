## #8773 - crossing joint rule accepts an exact retrace over the same two chords

**Decided.** In `crates/sim/src/verify/crossing_joint.rs` (`walks_touch`), after confirming
that both ends have a joined walk past them, stand within `snap` (`VERTEX_SNAP_SHARE * chord_tol`,
1 um at 0.01 mm), and have all four rays longer than `2.0 * snap`, excuse the pair as a touch
when both far points match within `CROSSING_TOUCH` (1e-9 mm, 1 pm):

```text
(same(u, v) && same(w, x)) || (same(u, x) && same(w, v))
```

The generators' exact crossing check (`crossed_pairs`) is unchanged.

**Why.** A retrace over a bent joint (such as moves 19/20 and 75/76 of the #8773 prism case,
where the joint vertices stand 0.11 um apart and both outer endpoints coincide) always puts a
ray of one walk along a ray of the other, so the existing near-ray rejection declined every
retrace. Matching both far points within `CROSSING_TOUCH` keeps the exact safety argument of
#7035: moving B's joint vertex by at most `snap` places B's two chords directly on A's track
without moving either outer endpoint. The 60,000-trial fuzz test keeps 0 hidden pass-throughs.

**Dropped.**
- Matching far points within `snap` (1 um) instead of `CROSSING_TOUCH` (1 pm). The study on
  #8773 showed that clears 121 of the 123 remaining findings on the two-slope roof mesh, but
  hides a real pass-through of that scale in the random-joint oracle (1 of 25,167 measured).
  Relaxing the crossing tolerance or changing the fuzz oracle requires a maintainer decision.
- Walking past ~1 um chords (the remaining 2 angled findings on the roof mesh).

**Cost to change later.** One 4-line guard in `crossing_joint::walks_touch`.
