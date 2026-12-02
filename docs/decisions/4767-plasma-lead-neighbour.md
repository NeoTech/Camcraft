## #4767 - Plasma with no part silhouette: the part is read by nesting

**What was decided.** When `plasma_profile` gets an empty part region, the
generator builds the part from the closed contours by nesting parity
(`sheet::nest::part_by_nesting`). A ring at even depth is material. A ring
at odd depth is a hole. The forbidden band comes from that part, as it does
from a given silhouette. Each lead, each small-hole lead-in and each lit
move (the kerf law) is judged against it. The note now says that the part
was read by nesting. Only a cut of open runs alone has no part and keeps the
old note.

**Why.** The generator already read a neighbouring ring as an outer part by
nesting parity, but it checked no lead against it. A 12 mm lead-in pierced
inside the neighbouring part at X28.389 Y17.639 and the call returned `Ok`.
The parity that gives the roles also gives the part, so one reading serves
the two. The empty region and the given silhouette `Region::new(loops)` now
give the same moves.

**Considered and dropped.**

- *Check only the leads, and leave the kerf law off.* Dropped. Two parts
  nearer than one kerf width passed: the cut of one part removed material
  of the other. With the part known, there is no reason to skip the law.
- *Refuse each call that has no silhouette.* Dropped. Sketch-only plates
  are legal input and the nesting reading is sufficient to judge them.
- *The literal test of the issue (`is_err` with a 12 mm arc lead).* Dropped.
  An arc lead that finds no room is halved up to `LEAD_TRIES` times, with a
  note, before a refusal. That is the rule with a given silhouette too. The
  12 mm lead is shortened to 3 mm and stays off the part. The pins assert
  that no pierce and no lit move is on a part, and that a straight lead
  under control compensation (one try) is refused by name.
- *The same change in `waterjet::emit` (and the laser).* Dropped from this
  PR: one issue, one branch. The defect is real there too and is filed as
  #4802. It can call the same helper.

**Cost to change later.** Small. The reading is one helper and one call.
A caller that wants no judgement must now give no closed contour, which no
caller does.
