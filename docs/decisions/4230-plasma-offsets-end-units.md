## #4230 - Tormach plasma post: work offsets 7-500 and end units

**What was decided.** `tormach-plasma.cps` declares `workOffsetMax = 500`
and `endUnits = "G20 G21"`.

- Offsets 1-6 post as `G54`-`G59`, as before.
- Offsets 7-9 post as `G59.1`-`G59.3`.
- Offsets 10-500 post as `G54.1 P<n>`.
- Offset 501 and above stay refused by setup name (the engine's refusal,
  now with "1-500").
- When `EndUnits` differs from the program unit, the unit word (`G20` or
  `G21`) stands on its own line after the last `G30`, immediately before
  `M30`.
- Explain names `G59.1`-`G59.3` as "WORK OFFSET 7" to "WORK OFFSET 9".

**Why.** The 1300PL runs PathPilot, the same control family as the Tormach
mill post. The issue cites the 1300PL operator's manuals (UM10720,
UM10770) for the offset tables and the unit words. The words and the
numbering are the same as in `tormach.cps` (#4228), so one Tormach shop
reads one convention. The unit word goes after the last move, so no
position is read in the new unit.

**Considered and dropped.**

- `G54.1 P1`..`P9` for offsets 1-9: dropped. The short words are the ones
  that the manual's own programs use, and existing programs must not change.
- An `endUnits = "note"` declaration: dropped. The control reads `G20` and
  `G21`, and the post already writes them in the header.
- A full recorded `.nc` golden file for each offset: dropped. The tests
  compare the whole posted program text inline, so no recorded golden
  moves and the cut does not regenerate anything.
- An explain meaning for `G54.1 P<n>`: dropped. `tormach.cps` has none, and
  Explain adds a comment only for a word that it knows.

**Cost to change later.** One manifest line and one function in the post,
and the expectations in `work_offset_index.rs` and
`tormach_plasma_post.rs`.

**Not verified here.** The control fact graph was not reachable from this
session. The manual pages that the issue names were not read again.
