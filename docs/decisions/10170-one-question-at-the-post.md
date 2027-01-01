## #10170 - One question at the post for the fixtures of the other setups

**What was decided.** The maintainer chose one question for the whole setup, at the post. When a
fixture of another setup stands where a setup cuts, the post gate (`fixture_elsewhere`) holds the
program and names each such fixture in one question: are they all off the machine while this setup
runs? A yes is one undoable command
(`ConfirmFixturesOff`), with one button in Issues, one MCP tool (`confirm_fixtures_off`) and one
option of `camcraft-cli process` (`--fixtures-off <setup>`). No has the same effect as no answer:
no program.

**The question is the default, and only a proof takes it away** (decided in
https://github.com/NeoTech/Camcraft/pull/10402#issuecomment-8275049887, after three rounds of reviews that
each found ways in that the check did not know). A fixture of another setup asks when it stands in the
stock of the setup, or nearer than the tools reach: the stock and each path, as wide as the cutter, the
shank, the holder with its body and the spindle where the machine states it. Where a rotary turns the work,
the space has the turn of the work too. This holds for each kind of operation, of machine and of post.

- **The one proof** is the reading of milling: each move of the path and each way in that a shipped mill
  post takes, and none of them meets the fixture. It counts for a milling operation with an upright tool,
  on a machine with no rotary axis, through an unchanged mill post of ours with no option of its own, and
  not after a stop.
- **No proof, so the question stays:** a lathe, turning and milling on a mill-turn, a wire machine, a
  probe, `M0`, `M1`, the pause between two setups, each section on a machine with a rotary (also an upright
  one, because the post turns the table from an angle that nobody states), a post or an option of a user, no
  stock, a path, a clearance height or a shape that nobody can read, and stops that nobody can read.
- **A new kind asks by itself.** The code names each kind of operation, of machine and of stop, and each
  post option, with no wildcard (`posting_way_read`). A new one does not compile before somebody says if it
  was read, and a new value has no proof.
- **The price** is more needless questions on a lathe, a wire machine, a rotary and after a stop. A finer
  reading for the lathe and the wire machine is #10438.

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
  body with no shape, or with a coordinate that is not a finite number, always counts. Where nobody can
  say how far the tools reach (no stock, no readable path or tool, a rotary with no stated place), each
  fixture of another setup counts. The first two are readings of the stopped branch of #10199.
- **For a job with a proof the path decides, not the stock.** The words of the decision are "inside the stock". The
  pre-read of #10208 has a job where a jaw only touches the stock and a cut runs out into it: the
  program posts through the jaw. So a fixture that a path meets counts in the stock, against it and
  beside it. A cut along the face of a jaw, with no gap, meets it. A jaw that no move meets asks
  nothing: a review note held some of those jobs before.
- **The program decides, not the paths alone.** The two reviews of #10402 found a rapid from copy to
  copy, from operation to operation and from part to part that went through a jaw with no question.
  Those moves are in no path of an operation. The check reads the sections of the post
  (`posting::sections`: the plan and the joined copies are those of the streams) and the moves beside
  them (`posting_way_in`).
- **Each way in that a post of ours takes is read, for each post.** The first version believed one way:
  across at the clearance height, or at the first point if that is higher. The posts take others.
  LinuxCNC and Tormach go across at the clearance height also where the R plane of a drill is higher, and
  Fanuc and Doosan go down to it first. Centroid goes across at the height where the last cut ended, or at
  the top of the travel after a tool change, and then straight down. So the check reads the way across at each height from the lowest of these to
  the highest, the whole way down over the last place and over the first one, and the lift. There is no
  branch for each post. Only the shipped Haas post (on a machine that states its safe Z) and Klartext are
  read at the top of the travel: they always go across there.
- **The posted text is the proof.** The test `every_post` posts jobs through every shipped mill post and
  compares each move of the text with what the check read. A new post is in it with no further step. It
  found the height of the last cut on Centroid, which no review had named.
- **The real way counts, not the clearance height.** The law for the own fixtures of a setup refuses
  each clearance height under the top of a fixture. A review counted 112 of 334 clear jobs that it
  would hold here. A fixture of another setup is mostly off the machine, so the check reads the real
  way of the cutter, the shank and the holder.
- **A rapid from a place that no document has gives no proof** (decided in
  https://github.com/NeoTech/Camcraft/pull/10402#issuecomment-8271502134). These are the first rapid of
  a file, one after a trip home, one in a new work offset and one after a tool change: a post can send X
  and Y to a stored point for the change (`G30` of Tormach), and an operator can move the axes. A fixture
  over the height of that rapid asks when it stands in the stock, or nearer than the tools reach. One that
  stands further out is named in the report and does not hold the post. After a stop the height is not
  known too, so the height of the fixture does not matter there.
- **How the steel of another setup stands here is not known**, so it is read as steel that turns with
  the work and as steel that stands still on the table. Its own mark is for its own setup. Steel that
  reaches across the rotary line cannot be judged by the swing, and counts.
- **The swing before an index is read** by the two clauses for the own fixtures (`index_swing`,
  `swing_standing`), with the fixture of the other setup as a guest. So one that stands further out than
  the tools reach asks too when the work or the head can meet it. Between a tilted cut and the next one no straight line gives the way: a fixture that stands over the
  clearance height counts there. A lower one is read against each height of the way down and of the lift,
  in each pose from the upright one to the tilted one, over the place where the first move starts and over
  the one where it ends.
- **X and Y home and the program end need no reading**: the posts move X and Y home, or to a place for
  the tool change, at the top of the travel only, and the lift to it is read.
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
- A hold for the first rapid of a program for each high fixture: it would ask also where the fixture
  stands far from each cut.
- One branch of the check for each post: a new post, or a change of one, would open the hole again.

**Limits.** A build with the same file version and without this check has neither the check nor the
notes that went. The proof is for the ways in that the shipped posts write, and a post that a user wrote has
no proof. A fixture can ask because another post would meet it: a question too many is smaller than a strike
with no question. In 1,600 random mill jobs, 443 programs are clear of each fixture. The question holds 30 of them with no stop
in the program, and 49 where the program pauses before a further setup.

**Cost to change later.** Small. The check is one module and one gate kind. Another state in the
digest needs a new prefix of the digest, and each stored yes is then asked again.
