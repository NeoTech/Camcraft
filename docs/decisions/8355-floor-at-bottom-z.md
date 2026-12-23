# docs/decisions - 8355

## #8355 - 3D Finish skips a flat floor that the STL's 32-bit rounding puts under Bottom Z

**What was decided.** Level ground that lies under the programmed floor by no
more than a skin is cut AT Bottom Z. The tip is held at `bottom_z`; it does
not follow the ground down. The skin is four steps of a 32-bit number at the
model's reach (the largest coordinate or span of the facets in the setup's
frame), never under 0.00001 mm and never over 0.001 mm: 0.000014 mm for a
30 mm part, 0.00014 mm for a 300 mm part. The law is in
`crates/motion/src/finishing3d/floor_skin.rs`, and the readers of the floor
rule (`support_at`, `support_grad`, `fold_best`, the corner passes, Geodesic)
all ask it.

- Only LEVEL ground is held (a normal that leans by at most 1 in 1000). A
  slope that runs under Bottom Z keeps the exact floor.
- A height that keeps the exact floor always wins over a held one, so a point
  that had an answer before keeps it to the bit.
- The clearance test (`ball_clear`, `TOUCH_EPS` = 1e-7) is unchanged, and a
  held centre has to pass it.
- Level ground deeper than the skin and inside the tolerance is still left.
  The 3D Finish now says so in a lost-coverage note, with the amount by which
  Bottom Z has to go down, and the operation reads `incomplete`.

**Why.** Binary STL stores 32-bit coordinates. The floor 16.22 is read as
16.219999313, while Bottom Z (stock top 25.399999619 less 9.18) is
16.219999619 in 64 bits. `TOUCH_EPS` covers 64-bit sums, and one 32-bit step
at 16 to 32 mm is 0.0000019 mm, so the whole floor was dropped without a note.

*Why four steps.* The floor and the face that Bottom Z is measured from are
each off by up to half a step. A turned setup mixes three axes (times 1.8),
and a file in inches is rounded before it is scaled (up to times 2): 3.5
steps. *Why the lower limit.* A setup's origin can stand far from the file's
own, and the file's step follows the file's coordinates: 0.00001 mm covers
coordinates to 128 mm. *Why the upper limit.* A micron is about the last digit that
a metric program writes, so a part far out cannot turn the skin into a depth
of its own.

**What was considered and dropped.**
- *A wider `TOUCH_EPS` on the floor, with the tip following the ground.* It is
  the smaller change, but it lets a path go under Bottom Z by the skin. Held
  at the floor, no path goes lower than it did before.
- *A fixed skin of 0.00001 mm.* Simpler, but one 32-bit step passes it at
  128 mm, so parts of a normal size would keep the fault.
- *The skin on slopes too.* A slope loses no floor to the rounding, only
  microns at its foot, and every path over a slope that dips under Bottom Z
  would have moved.
- *The finish tolerance as the skin.* #4755 decided that the tolerance is no
  slack on the floor. That stands.
- *Rounding Bottom Z to 32 bits.* Bottom Z is the user's number, it is shared
  with other operations, and a turned setup's floor is no 32-bit number.

**Stamps.** The scoped salt `floor-at-bottom-z-8355` makes the caches of the
kinds that ask this law read Stale once: 3D Finish (not Waterline), 5-Axis
Parallel, 5-Axis Flow, Swarf, Advanced Swarf and Rotary Parallel. A narrower
scope (only models with such a floor) needs the facets, which a stamp does not
read. The multi-axis and rotary kinds get the held floor but not the note.
Four examples (rough-finish, five-axis, wrapped, first-continuous-4axis-part)
are restamped; their moves do not change.

**What it would cost to change later.** The numbers are constants of one file,
and its tests pin them. A change moves only paths over level ground within the
skin under Bottom Z, and needs a new salt.
