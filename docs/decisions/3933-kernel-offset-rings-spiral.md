## #3933 - Path kernel Offset rings: one continuous constant-engagement spiral that ends in the wall ring

Sub-PR of `side/path-kernel`. Kernel code only: the old planner does not
change, and no operation switches its default. The maintainer's decision of
2026-11-28 (#3933 comment, answer "yes please"): Offset rings winds outward
as one continuous curve, with no straight step from ring to ring, the
spacing set by the optimal load, and one wall ring finishes the pocket. This
replaces item "Dropped: the outward spiral and the morph" of
`docs/decisions/4026-kernel-load-control.md` for `Reach::Rings`.

**What was decided**

1. **Where.** The load stage (K3) makes the spiral for
   `LoadControl::ConstantEngagement { reach: Rings }`:
   `crates/pathkernel/src/load/spiral.rs` (the plan),
   `spiral_law.rs` (the level spacing), `spiral_morph.rs` (one revolution
   and the band check). A spiral changes guide curves only: it adds no
   entry, no link and no lift (record "Stage 3"). The link stage proves the
   join onto the wall ring as each other hop; it is a stay-down link of no
   length.
2. **The levels.** The level depths come from the engagement law of a
   circular path (Stori & Wright 2000), ported from the held work at
   `458c6ee82` (`offset_law.rs`): the step out from a level holds the
   load's contact angle on the tightest round stretch of the level, read on
   the rim of the stage's own read (`r + 0.75 h`). On straight walls the
   step is the load width; round a small core it is less; the floor is
   15 % of the width. The law aims at 92 % of the load on round stretches
   (the raster reads a curved wall a few percent heavier). The core level
   stands at most half the tool radius in from the deepest point. At 0.9 r
   (the held value) the core lap on the disc read up to ae/D 0.40 on the
   law kit's walk; at 0.5 r it reads within the load.
3. **The tree of levels.** Level 0 is the guide's wall ring (the ring at the
   finish offset). Each loop of each deeper level hangs under the loop of
   the level before that holds it. A chain of nested levels with one loop
   each is one curve: a lap of the deepest loop (the core), then one
   revolution from each level into the next one out. Where the levels
   branch (two lobes), each lobe chain is cut first as a spiral of its own
   that ends with a whole lap of its outer ring; then the chain that holds
   them.
4. **The morph.** Held & Spielberger 2009: each revolution blends one
   offset into the next by arc length. Each point of the outer ring pairs
   with its foot point on the inner ring. The held work paired each inner
   point with its nearest point on the outer ring; on square levels that
   cut across each corner, and the next revolution took the corner at full
   width. A revolution is kept only when it stays in the band between its
   two rings: no crossing with either ring or itself, and each inner point
   inside the outer ring and outside the inner ring (a walk through a ring
   vertex touches, and does not cross). Else the ring is finished whole and
   the next ring starts a new curve, and the link stage proves that hop.
   Each break is named: one status line note (`SPIRAL_BREAK`) with the
   count of breaks and the first place (review of #4573).
5. **The wall ring.** The spiral of the outer chain ends on the seam of the
   wall ring (a vertex of the guide's own ring). The wall ring is the last
   curve: the guide's ring, restarted at that seam, so its data stays.
6. **Guards, each a named fallback** (`Fallback`, used "offset rings one by
   one", the K3 ring insertion of `rings.rs`): a start side that is not
   Inside; a region with a stock edge; a load above half the diameter;
   guide curves that are not plain rings (exact circles keep their circle
   data, law of `later_stages`); an area with an island or more pieces; no
   single wall ring; a level not inside the level before; more than 64
   nested branch points; a spiral that leaves more than 0.1 mm2 of the
   cutter-centre area uncut beyond what the rings leave.
7. **Reads.** The plan is read with the stage's one law. A read above the
   cap is named: `FRESH_CUT` on the core lap with no earlier pass beside
   it, else `SPIRAL_CORNER` (a sharp corner of the levels).

**Readings** (law kit, tool r 4 / 2 mm; "hot" = feed reads above the cap,
cuts and stay-down links, on the kit's walk):

| Fixture | Rings one by one, load control None | Constant engagement (spiral) |
|---|---|---|
| Disc r 12, load 0.25 | 4 curves, 7 hot, worst 0.305 | 1 spiral + wall ring, 0 hot, worst 0.128 |
| Two lobes and a neck, load 0.4 | 9 curves, 253 hot | 3 spirals + wall ring, 255 hot |
| Rectangle 30 x 20, load 0.25 | - | 1 spiral + wall ring, corners up to 0.99, named |
| Pocket with an island, load 0.2 | 12 curves, 249 hot | named fallback: ring insertion, 29 curves, 132 hot |

**Why.** The maintainer asked for it in his own words (#3933). The step from
ring to ring is a full-width feed. The spiral removes it, and on round walls
the law spacing holds the load.

**Dropped.**

- Corner rounding of the levels (an opening, `rho = min(d, ae)`): tried. The
  lobes then fell back to the rings one by one (coverage guard), and the
  disc read worse. Follow-up #4570 (Pateloup, Duc & Ray 2004).
- A core lap size picked by reading the lap on the stage's stock: the stage
  does not see the entry bore, so it reads each core lap as a slot.
- A new `Family::Spiral`: an open `Family::Ring` curve already exists (ring
  pieces), and each later stage accepts it.
- The `hot1 <= hot0` pin of K3 counted cut steps only; it now counts the
  stay-down links too, as they feed at depth. On sharp-cornered levels the
  two plans read within 2 % (the lobes), and the pin allows that (#4570).

**Cost to change later.** The spiral is three files behind one call in
`load/stage.rs`; the fallback keeps the K3 ring insertion. A corner rule
(#4570) changes `tree` in `spiral.rs` only.
