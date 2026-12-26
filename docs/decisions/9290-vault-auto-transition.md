## #9290 - Circular vault, Pass start Auto: the first helix between two levels, with each link

**What was decided.** The first helix between two levels of a ring starts one
stepdown and 0.1 mm over the first level of the ring, with each level link.
#9237 did this through the plunge height. Only a Clearance link reads the
plunge height. A Keep-down link starts the helix at the level above.

An Auto vault with a transition reads Stale one time (salt
`circular-vault-auto-first-helix-9290`).

**Why.** A Plunge or a Ramp cuts the first level on the ring itself. The orbit
of a helix is beside the ring, over core that stands one stepdown higher. With
Keep down, the first turn met that core: 3.07 mm deep (helix radius 1) and
3.15 mm deep (radius 2) at a 2 mm stepdown, and the jobs posted. This is the
cause that the issue left open for the Ramp entry. A Plunge entry has it too.
Each later helix follows the first one, so it starts at its level as before.

The other parts of the issue (the pitch of the transition, the stock over
Top Z, the bowl) are in #9237. The tests here also hold those parts.

**Dropped.**

- A lift to clearance before the first helix. The user chose Keep down, and
  only the start of the helix must be higher.
- The higher start for each helix. The others would turn in air.
- To let a path keep its stamp. A path from a build between #9237 and this
  change can hold the deep cut.

**Cost to change later.** `Motion::helix_over` is set in `walk_ring`
(`circular_levels.rs`) and read in one line of `descent.rs`. The salt is in
`stamp_9290.rs`.
