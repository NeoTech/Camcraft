## #4802 - Waterjet and laser with no part silhouette: the part is read by nesting

**What was decided.** When `waterjet_profile` gets an empty part region, the
generator builds the part from the closed contours by nesting parity
(`sheet::nest::part_by_nesting`, the helper of #4767). A ring at even depth
is material. A ring at odd depth is a hole. The forbidden band comes from
that part, as it does from a given silhouette. Each lead, each tight-hole
centre pierce and each lit move (the kerf law) is judged against it. The
note now says that the part was read by nesting. Only a cut of open runs
alone has no part and keeps the old note. The laser profile uses the same
generator, so it gets the same rule in the laser's voice.

**Why.** With an empty region the generator set `forbidden` to `None`. Then
`sheet::lead::clear` passed each lead and the kerf law did not run. On nine
20 x 20 parts 2 mm apart, a 10 mm arc lead-in pierced at X26.866 Y16.366,
on a neighbouring part, and the call returned `Ok`. This is the rule of
#4767 for the plasma profile: one reading gives the roles and the part. The
empty region and the given silhouette `Region::new(loops)` now give the
same moves and the same refusals.

**Considered and dropped.**

- *Check only the leads, and leave the kerf law off.* Dropped. Two parts
  nearer than one kerf width passed: the cut of one part removed material
  of the other. With the part known, there is no reason to skip the law.
- *Refuse each call that has no silhouette.* Dropped. Sketch-only plates
  are legal input and the nesting reading is sufficient to judge them.
- *A second helper in `waterjet`, to avoid the stack on #4853.* Dropped.
  Two copies of one safety rule can drift. The PR is stacked on #4853 and
  calls its helper.
- *A change to the laser test `an_open_run_and_a_missing_silhouette_say_so_in_the_lasers_words`.*
  Dropped. Its input is one open run and no closed contour. Such a cut has
  no part to read, so the old note is still correct there. A new laser test
  pins the new rule.

**Cost to change later.** Small. The reading is one helper and one call.
A caller that wants no judgement must now give no closed contour.
