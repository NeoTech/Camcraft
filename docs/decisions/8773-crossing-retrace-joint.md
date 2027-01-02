## #8773 - crossing joint rule accepts an exact retrace over contiguous straight flat same-Z walks

**Decided.** In `crates/sim/src/verify/crossing_joint.rs` (`walks_touch` + `retrace_sides` +
`flat_retrace_side`), after confirming that both ends have a joined walk past them, stand within
`snap` (`VERTEX_SNAP_SHARE * chord_tol`, 1 um at 0.01 mm), and have all four rays longer than
`2.0 * snap`, excuse the pair as a touch when both far points match within `CROSSING_TOUCH`
(1e-9 mm, 1 pm):

```text
same(u, x) && same(w, v)
```

(`same(u, v) && same(w, x)` is unreachable because `proper_cross_touch` already rejects
pairs whose ends stand within `CROSSING_TOUCH`.)

AND both chords are straight and flat at the exact same depth `z`
(`za0 == za1 && zb0 == zb1 && za0 == zb0`) with each participating end adjacent to a
contiguous straight flat `Feed` move at exact depth `z`:
- `m.kind == MoveKind::Feed && m.from.z == z && m.to.z == z` (rejecting `Plunge`, `Rapid`, and
  vertical/ramped `Feed` moves),
- `m.arc.is_none()` (rejecting `XY`, `XZ`, and `YZ` arcs because the retrace match reads chord
  endpoints only; XY arcs with 9 um sagitta can differ by 9-18 um from straight moves or
  oppositely bulged arcs while sharing chord ends),
- `gap <= CROSSING_TOUCH && span > 2.0 * CROSSING_TOUCH` (preventing `walk_ends` from skipping
  past a `<= 1e-9` mm micro-stub into a move at another Z).

The gate does not read `axis` (no path is known to reach law (a) with differing tool axes).
The generators' exact crossing check (`crossed_pairs`) is unchanged.

**Why.** A retrace over a bent joint (such as moves 19/20 and 75/76 of the #8773 prism case,
where the joint vertices stand 0.11 um apart and both outer endpoints coincide) always puts a
ray of one walk along a ray of the other, so the existing near-ray rejection declined every
retrace. Matching both far points within `CROSSING_TOUCH` on contiguous straight flat same-Z
walks keeps the exact safety argument of #7035: moving B's joint vertex by at most `snap` places
B's two straight chords directly on A's track at the same cut depth without moving either outer
endpoint.

**Saved jobs.** A held job saved before this change stays held when opened on this head and
cannot post; `generate` with no name makes nothing (it is not marked Stale). Running Generate
on the operation lifts the hold. No stamp salt is needed.

**Dropped.**
- Matching far points within `snap` (1 um) instead of `CROSSING_TOUCH` (1 pm). The study on
  #8773 showed that clears 121 of the 123 remaining findings on the two-slope roof mesh, but
  hides a real pass-through of that scale in the random-joint oracle (1 of 25,167 measured).
  Relaxing the crossing tolerance or changing the fuzz oracle requires a maintainer decision.
- Walking past ~1 um chords (the remaining 2 angled findings on the roof mesh).

**Cost to change later.** `retrace_sides` / `flat_retrace_side` and the retrace guard in
`crossing_joint::walks_touch`.
