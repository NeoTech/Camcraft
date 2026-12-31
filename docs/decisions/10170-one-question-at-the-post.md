## #10170 - One question at the post for the fixtures of the other setups

**What was decided.** The maintainer chose one question for the whole setup, at the post. When a
path of a setup meets a fixture of another setup, the post gate (`fixture_elsewhere`) holds the
program and names each such fixture in one question: are they all off the machine while this setup
runs? A yes is one undoable command
(`ConfirmFixturesOff`), with one button in Issues, one MCP tool (`confirm_fixtures_off`) and one
option of `camcraft-cli process` (`--fixtures-off <setup>`). No has the same effect as no answer:
no program.

These points were open, and the writer took them:

- **The answer is a digest of the state**, on the setup: the solids of the named fixtures where
  they stand, the stock, and the program of the setup: the paths with their pattern copies, in the
  order in which they post, with the clearance height of each one and the place that the tool comes
  from. A yes for one order does not cover a rapid of another order. The numbers are on the lattice
  of the paths, so a save and an open keep the answer. A name is not in the digest.
- **The file has one optional key and no version step** (`fixtures_off`). A build with the same file
  version that does not know the key drops it, and a build of this version then asks again. A
  released build before this one has a lower file version and refuses the file (0.34.0: "unsupported
  project version").
- **A question waits for current paths.** While a path is missing or old, the post has that
  refusal, and an answer would not outlive the new path.
- **What cannot be judged counts.** A body that is no closed solid is read by its box. A flat one
  has no end on the axis where it is flat, because one facet does not say how thick the steel is. A
  body with no shape, or with a coordinate that is not a finite number, always counts. The two are
  readings of the stopped branch of #10199.
- **The path alone decides, not the stock.** The words of the decision are "inside the stock". The
  pre-read of #10208 has a job where a jaw only touches the stock and a cut runs out into it: the
  program posts through the jaw. So a fixture that a path meets counts in the stock, against it and
  beside it. A cut along the face of a jaw, with no gap, meets it. A jaw that no move meets asks
  nothing: a review note held some of those jobs before.
- **The program decides, not the paths alone.** The two reviews of #10402 found a rapid from copy to
  copy, from operation to operation and from part to part that went through a jaw with no question.
  Those moves are in no path of an operation. The check reads the sections of the post
  (`posting::sections`: the plan and the joined copies are those of the streams) and the moves beside
  them: the lift after the last cut, the way down with the next tool over the last cut, the way across
  at the clearance height, and the way down to the first point. The shipped Haas post (on a machine
  that states its safe Z) and Klartext go across at the top of the travel, so only the way down is read.
- **The real way counts, not the clearance height.** The law for the own fixtures of a setup refuses
  each clearance height under the top of a fixture. A review counted 112 of 334 clear jobs that it
  would hold here. A fixture of another setup is mostly off the machine, so the check reads the real
  way of the cutter, the shank and the holder.
- **A move from a place that no document has is named, and does not hold the post**: the first rapid
  of a file, the one after a trip home, and the one in a new work offset. The report says that it is not
  judged against each fixture that stands over the clearance height. On a lathe, a mill-turn and a
  wire machine the ways between the cuts are such moves too.
- **The swing before an index is read** by the two clauses for the own fixtures (`index_swing`,
  `swing_standing`), with the fixture of the other setup as a guest, when a path of the setup tilts.
  Between a tilted cut and the next one no straight line gives the way: a fixture that stands over the
  clearance height counts there.
- **X and Y home and the program end need no reading**: the posts move X and Y home, or to a stated
  tool change place, at the top of the travel only, and the lift to it is read.
- **The first turn of a rotary operation counts** as a path (#9993), for the mounted post and for
  each other one.
- **A script that is given at the post** can go across at another height than the mounted post. What
  only that script does holds the post, with the words "select that post first", as #9876 does.
- **An operation on the fixture itself**, or on a stock that is made from it, makes no question.
- **The review notes that had only this reason go.** A note stays when the body stood in the stock
  before the step (it can be the part), when places are stored, and for a fixture of the same setup.
- **The note that stays at the insert or the first import of a fixture names it** (`came_in`). It
  said that the part was moved, and no part moved there. A tag keeps its text: that body stood in
  the stock and can be the part.

**Why.** The notes were written by each command that could bring the pair there, and each new
command was a new gap: eight were repaired one by one, and seven were open. The state at the post
does not depend on the command. One question also replaces one review for each operation.

**Considered and dropped.**

- A note for each operation, for each remaining command: the list of commands has no end.
- A refusal with no answer: a usual second setup holds the part on faces that the first one cut.
- An answer that stays after a change: the person did not see the new state.
- A version step of the file: the lost key only asks again.
- A second list of the moves between the cuts, apart from the post: the two could drift.
- A hold for the first rapid of a program: it would ask in each job with a high fixture of another
  setup, also where it stands far from each cut.

**Limits.** A build with the same file version and without this check has neither the check nor the
notes that went. The way across is the one that the shipped posts write. A post that a user wrote is
read the same way. Centroid goes across at the top after a tool change, and is read at the clearance
height: that can ask with no need, and never the other way round.

**Cost to change later.** Small. The check is one module and one gate kind. Another state in the
digest needs a new prefix of the digest, and each stored yes is then asked again.
