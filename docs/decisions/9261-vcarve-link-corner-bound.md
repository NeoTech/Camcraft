## #9261 - V-Carve `link_ok` exact per-edge convexity check (and #9229 / #9240 note)

**Decided.** `vcarve_walk::link_ok` certifies each whole link move against
every outline edge using exact per-edge convexity (`Outline::link_clears` in
`crates/motion/src/machining2d/vcarve_axis.rs`), with no subdivision and one
pass over the outline edges.

- Where the cone radius exceeds `ALLOW`, the path keeps `0.0025 mm`
  (`0.25 * ALLOW`) of wall clearance across the whole move, certified by
  checking segment crossings and the closed-form minimum of
  `|P(t) - s.a| - need(t)` on `[t0, t1]` when `|dr| < len`.
- Where a stroke runs out to the edge (cone radius at or below `ALLOW`, tip
  moving straight up to Top), the move keeps between `0` and `0.0025 mm`
  without crossing the outline.
- `stamp_9261` marks saved V-Carve caches Stale once so projects saved with
  an uncertified move across a sharp corner regenerate.

**Addendum to #9229 Limits (#9240).** The 30-degree rule of #9193 also
refuses each floor radius that ends over Bottom, with each V-bit; that is a
visible refusal, and setting Bottom at the start of the radius is a way round
it.

**Dropped.** 0.25 mm uniform sampling (missed sharp corners between samples)
and 1-Lipschitz interval bisection with `MAX_SPLITS = 4096` (refused straight
walls longer than 61.44 mm and inflated `Outline::work`).

**Cost to change.** Small: `Outline::link_clears`, `vcarve_walk::link_ok`,
and `stamp_9261.rs`.
