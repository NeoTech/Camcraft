## #8210 - Rotary Flow refuses a bull nose whose flute ends inside its corner

**What was decided.** Rotary Flow refuses a bull-nose tool whose flute length is
shorter than its corner radius, by name and with the words of Rotary Guided. A
flute that ends exactly at the top of the corner is taken. Each other bull nose
stays as it was. The "Known limit: a false `Gouge` on the bull nose" of the
entry of #7523 slice 2 is over: since #8190 the check reads the corner at its
true depth, and two programs of the cutters named there are pinned as clean.

**Why.** Each pass of Rotary Flow turns the tool. The check reads the corner on
the core of the cutter there, and that core exists only when the flute reaches
the whole corner. For a shorter flute the check keeps its old reading, which can
call a clean pass a gouge. Measured on oval bars, 30 programs each:

| Bull nose | False `Gouge` |
|---|---|
| Flute over the whole corner, reading of before #8190 | 12 of 30 |
| Flute over the whole corner, now | 0 of 30 |
| Flute ends inside the corner, now | 22 of 30 |

No program that posts is lost: each Rotary Flow program of a flat or bull-nose
tool is held at the post ("flat or bull-nose rest unmeasured").

**Considered and dropped.** To keep the short flute and only write the limit
down: the user then sees a gouge that is not there, and no way on. To read the
rim where such a flute ends: a new law of the check for a cutter that few people
have.

**Cost to change later.** One call in `rotary_flow_cutter`.
