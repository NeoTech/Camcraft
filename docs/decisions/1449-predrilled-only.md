## #1449 - "Pre-drilled only" on the 2D Pocket

**What was decided**

- The choice is a second flag, `Approach::predrilled_only`, beside
  `Approach::predrilled`. It is `false` by default. The project file and
  the MCP DTO write `predrilled_only` only when it is on. The stamp gets
  the byte `0xCF` only when it is on. Thus each stored operation keeps its
  digest and its file text.
- The flag is read only with pre-drilled entry. The door
  (`OpParams::is_sane` and `named_refusal`) refuses the flag without
  pre-drilled entry, and refuses it on each kind that is not the 2D Pocket.
  The texts are `PREDRILLED_ONLY_NEEDS_ENTRY` and
  `PREDRILLED_ONLY_POCKET_ONLY`.
- A refusal stops the whole operation. No toolpath is stored, so nothing
  posts. The refusal uses the path of the other entry refusals: the note
  prefix `approach::PREDRILLED_ONLY_REFUSAL`, which `approach::refusal`
  reads and the pocket generator returns as its error.
- Three places refuse:
  1. The application, when no hole is proved for the pocket
     (`predrilled_entry::only_refusal`). The text repeats the reason of
     each hole that was left out, with its numbers.
  2. The level entry (`machining2d::predrilled::unserved`), when no proved
     hole serves that level. The text has the level Z and the same reason
     that the note gives without the flag.
  3. The pass link (`ladder_links::pass_link` and the descent without a
     certified area), when the next pass start is in material that the path
     did not clear. That is a second piece of the area, or a lifted pass
     start whose cutter rim is over stock (for example the closing pass of
     a Zigzag). Without the flag, the pass link plunges, helixes or ramps
     there. The proof is the full cutter disc (`plunge_law::disc_cleared`),
     not the core of the centre-cutting law (rework of the change request
     of 2026-12-04 on #5477).
- A file that holds the flag on any operation is saved at the conditional
  project version 94 (`PREDRILLED_ONLY_PROJECT_VERSION`), above v93. A file
  without the flag keeps its version. A reader of v88 to v91 or of v93
  ignores the unknown key: it would keep pre-drilled entry, drop the strict
  choice and regenerate a helix or ramp where the saved operation was
  refused. With v94 it refuses the file by its version. This build reads
  v94 natively (`apply.rs`). This is a breaking change of the file format
  (rework of the pre-check of 2026-12-04).
- The step moved from v92 to v94 at the merge of `main` of 2026-12-05.
  `main` got the conditional step v93 for the retract feed of the 2D Pocket
  (#4719, `RETRACT_FEED_PROJECT_VERSION`), which left v92 free for open
  PRs. A reader of #4719 alone accepts v93 and refuses each other number
  above v91. With v92 below v93, the newest version would be 93, and a file
  with both keys would be saved as v93: that reader would open it and drop
  the strict choice. With v94, a file with both keys is v94 and that reader
  refuses it. A file with the retract feed only stays v93.
- v92 is not a version of this build. It maps no v92 file to the project
  shape, so a v92 file is refused with `UnsupportedVersion(92)`. The pin of
  `main` (`project_roundtrip/pocket_retract_feed.rs`) keeps that refusal.
  Its line `NEWEST_PROJECT_VERSION == RETRACT_FEED_PROJECT_VERSION` is now
  `>=`, because a step stands above v93.
- With the flag on and a proved hole for each level, a path that makes no
  descent into stock is the same as without the flag, move for move. Tests
  pin this in `motion` and `app` on a Waterline pocket. A Zigzag of the
  same block lifts to a pass start over uncut stock: with the flag on it is
  refused by that site.
- The UI switch "Pre-drilled only" is in the group "Entry positions
  (pre-drilled)". The group hides it while the group is off. When the user
  turns the group off, the draft turns the switch off too, so Apply does
  not meet the door refusal.

**Why**

- The issue says: "Regions with no entry position keep the helix or ramp,
  or are refused if the user chose pre-drilled only". A user who sets the
  choice does not want the tool to enter material in a different way. A
  silent helix or ramp would break the Prime Directive rule that a choice
  is never dropped without a diagnostic.
- A second flag keeps each reader of `predrilled` unchanged. The open
  slices of this issue (Slot, 2D Adaptive, 3D Pocket) read that flag. An
  enum in its place would change each of those readers and each stored
  file.
- A refusal of the whole operation is the stricter reading. An operation
  that cuts one piece and leaves a different piece is a part result that
  the user cannot see in the posted program.
- The pass link is refused because a plunge into material there is an
  entry that no hole serves. The first slice re-seats the plan on one hole
  only, so a second piece has no entry position today.

**Considered and dropped**

- An enum `Off / Preferred / Only` in place of the two flags. Dropped: it
  changes the file key and each reader, and it conflicts with the open
  slices.
- To skip a piece that has no hole and cut the others. Dropped: the user
  gets a program that leaves material without a refusal.
- To let the pass link enter a second piece down a second proved hole.
  Dropped for this slice: it changes the posted path of each pre-drilled
  pocket that has the flag off. It stays as remaining work.
- No version step (the serde-default law of the other approach keys).
  Dropped: an old reader would silently lose the refusal.
- An unconditional step of `PROJECT_VERSION`. Dropped: each file would
  then be refused by older readers, also without the flag. The
  conditional steps v89 to v91 use the same pattern.
- To keep the step at v92, below the retract-feed step v93. Dropped: the
  save writes the highest step of the keys that a file holds. A file with
  both keys would say 93, and the reader of #4719 would open it without the
  strict choice.
- To keep v92 readable beside v94. Dropped: no release and no merged commit
  of `main` wrote v92 with this key. Only the unmerged heads of this PR
  did. A second accepted number is a path that no test of a real file
  covers, and `main` already pins that v92 is refused. A file that a build
  of this branch saved as v92 opens again when its `version` is set to 94
  by hand.
- One shared step for the retract feed and "pre-drilled only". Dropped: a
  build of `main` already reads v93 without the strict key, so v93 cannot
  carry it.
- The core law (`plunge_law::into_solid`) as the proof of the strict pass
  link. Dropped (#5477 review): it accepts a cut half a radius off the
  axis, so the rim of the cutter can feed down into stock.
- Only the exact centre-line proof of `machining3d::reentry`. Dropped: a
  pass start between two cleared neighbour passes would be refused. The
  grid proof with a margin covers that case and stays sufficient.
- To keep the Zigzag stay-down at its closing pass start so that it does
  not lift. Dropped for this slice: it changes the posted path with the
  flag off. A refusal is the safe result.
- A refusal at the post only. Dropped: the generator already has the
  refusal path, and the operation must show the diagnostic when it is
  generated.

**Cost to change later**

- If a later slice gives each piece its own hole, the pass link refusal
  becomes less frequent. The flag, the file key and the stamp byte stay.
- If the other kinds (Slot, 2D Adaptive, 3D Pocket) get the choice, each
  kind adds its refusal in its own generator and is removed from the
  door's `PREDRILLED_ONLY_POCKET_ONLY` check.
