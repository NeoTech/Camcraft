# docs/decisions/10033-support-under-a-grip-step

## #10033 - A block on the vise floor says nothing when the part is shown to lie on the grip steps

**What was decided.** The frame of a vise with a grip step is on the step, and the floor of
the vise is lower. The seat check counts the height of a block from the frame. So a block on
that floor puts the part too high, and the vise is held. That hold now goes for one kind of job
only (`seat_check_on_the_step`): a part that is shown to lie on the two steps. All of this must
be true at the place where the vise is drawn:

- The part touches the ledge of each jaw, 1 mm or more past its edge (half of a ledge that is
  narrower than 2 mm). This is read at single points, never over grid cells. On
  an uncut model a point is a box of 0.02 mm to each side: with no size, rounding can lose it.
- Its weight is between the points that touch, clear of their edge by one grid cell.
- Nothing of it hangs under the steps between the jaws.
- Both jaws meet it on faces, over 1 mm of height for sure. The height is read in twelfths of
  the jaw, and two of them can be touched in part only, so a step under 1.2 mm deep never passes.
- Each block that carries it stands on the floor of the vise, with its top at the step or lower,
  and no block stands in a jaw.

Such blocks then carry nothing, and the job is judged as the same job with no block. If one of
these is not shown, the vise keeps the finding of before: its words, and whether a seat is
offered. The facts of a hold ask the same question, so they say "on the step".

**Why so narrow.** On `main` each block on the floor under a part in such a vise was held. That
was wrong for the job of the issue, but it also covered real faults: a part over the step that
tips on a support with 1 mm in the jaws, a part with its foot between the steps, a part between
soft jaws that nothing carries.

**What was considered and dropped.**

- To count the real top of each block and take the step as a carrier by its height. It released
  the faults above.
- To read the ledge as a strip over the grid of a stock that is cut. A strip that is narrower
  than two cells takes the cells beside it, so after a mill of 40 mm or more a foot 1.6 mm beside
  the ledge was read as a foot on it.
- To drop a low block also when another block is wrong. The hold then offered a seat that takes
  the vise off a part that lies right.
- To let a support with its top over the step carry the part when it lies flat and is gripped.
  The issue asks to hold it, and the jaws are only as high as the step is deep.
- To release a support under a part between soft jaws. The part does not lie on the steps, so it
  needs a rule of its own. The hold is on the safe side.
- To let parallels stand on the floor under a grip step. CamCraft does not fit a pair into such a
  vise (`fit_under_stock` refuses it).

**What it would cost to change later.** Little: it is one question in one file. Nothing of it
is saved in a project.
