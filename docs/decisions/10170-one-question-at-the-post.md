## #10170 - One question at the post for the fixtures of the other setups

**What was decided.** The maintainer chose one question for the whole setup, at the post. When a
fixture of another setup stands where a setup cuts, or close to it, the post gate (`fixture_elsewhere`)
holds the program and names each such fixture in one question: are they all off the machine while this setup
runs? A yes is one undoable command
(`ConfirmFixturesOff`), with one button in Issues, one MCP tool (`confirm_fixtures_off`) and one
option of `camcraft-cli process` (`--fixtures-off <setup>`). No has the same effect as no answer:
no program.

**A near fixture always asks** (the default is decided in
https://github.com/NeoTech/Camcraft/pull/10402#issuecomment-8275049887, and the way with no proof in
https://github.com/NeoTech/Camcraft/pull/10402#issuecomment-8280941054, with the `Maintainer:` line
https://github.com/NeoTech/Camcraft/pull/10402#issuecomment-8281117984). A fixture of another setup asks when
it stands in the stock of the setup, or nearer than the tools reach: the stock, each path and the places that
the tool comes from, as wide as the cutter, the shank, the holder with its body and the spindle where the
machine states it. Where a rotary turns the work, the space has the turn of the work too. This holds for each
kind of operation, of machine, of post and of option.

- **There is no proof that a near fixture is clear.** An earlier version of this change had one: it read each
  move of milling and each way in of the shipped posts, and took the question away when none of them met the
  fixture. It read the settings of the document, and a program has more in it. These ways past it were found
  and are tests now (`past_the_proof`, `random_posts`, `no_proof`): a stop that a post writes at a tool
  change or for a tool that is loaded by hand, a stop after a probe in the setup before, an option of one run,
  an option of a post that is named at the post, a setup that is not the active one and has its own settings,
  one file for each operation, a mirrored setup on the same work offset, and a stated safe height under the
  top of the travel.
- **Nothing is read from the post for the question**, so a new post, option or stop cannot take it away.
- **The price** is more needless questions. In 1,600 random mill jobs, 443 programs are clear of each
  fixture, and the question holds 328 of them (74 %). With the proof it was 79 (18 %). Those jobs put most
  fixtures near the work on purpose. The usual job with two vises asks too: the drawn vise of Setup2 stands
  beside the block that Setup1 faces (`carried_vise_seat`). It is one question for the setup, and a change
  of a cut does not ask it again.
- **A finer proof is work for v0.36.0.**
- **Where nobody can say what is near, each fixture asks**: no stock, a path or a tool that cannot be read, a
  rotary with no stated place, and a program that has a mirrored setup in it (`set_wcs_flip`), because the
  posted place is not the drawn one there.

**A yes covers exactly the named fixtures** (the five rules of comment 8280941054): each with its shape and its
place, for this setup at its place. A cut, a feed, a tool, the order, the stock and the machine only decide
which fixtures are named. So a change of them keeps the yes, and asks again only when it brings a fixture within
reach that the yes does not cover. A moved fixture, another shape, and another place of the setup ask again.

These points were open, and the writer took them:

- **The answer is a list of marks on the setup**, one for each fixture: a digest of its name, its shape and
  place, and the place of the setup. The name is in it, so an equal jaw that takes the place of the first one
  asks: the person was not asked about that one. The numbers are on the lattice of the paths, so a save and an
  open keep the answer.
- **The place of a setup** is its zero, its turn, its work offset, a mirrored axis, and where a rotary or a part
  in the spindle holds the work. Each field of the setup record is sorted by hand into this list or out of it,
  so a new field does not compile before somebody decides it.
- **A fixture that nobody can read** (no shape, or a number that is none) can have a yes, or the job could never
  post. That yes is for the program of that moment: each change of the stock or of the cuts asks again.
- **The file has one optional key and no version step** (`fixtures_off`). A build with the same file
  version that does not know the key drops it, and a build of this version then asks again. A
  released build before this one has a lower file version and refuses the file (0.34.0: "unsupported
  project version").
- **A question waits for current paths.** While a path is missing or old, the post has that
  refusal, and nobody can say which fixtures the new path names.
- **What cannot be judged counts.** A body that is no closed solid is read by its box. A flat one
  has no end on the axis where it is flat, because one facet does not say how thick the steel is. A
  body with no shape, or with a coordinate that is not a finite number, always counts. Where nobody can
  say how far the tools reach (no stock, no readable path or tool, a rotary with no stated place), each
  fixture of another setup counts. The first two are readings of the stopped branch of #10199.
- **A fixture that only touches the stock, or stands beside it, is near too.** The words of the decision are
  "inside the stock". The pre-read of #10208 has a job where a jaw only touches the stock and a cut runs out
  into it.
- **Further out, a fixture asks only when something meets it**: a path, the turn of the work or the head, or
  the first turn of a rotary. The space of the tools is one box round the stock, the paths and the places
  that the tool comes from, so each straight way between two of them is in it.
- **A rapid from a place that no document has** (decided in
  https://github.com/NeoTech/Camcraft/pull/10402#issuecomment-8271502134): the first rapid of a file, one
  after a trip home, one in a new work offset and one after a tool change. A fixture that stands further out
  than the tools reach, and over the height of that rapid, is named in the report and does not hold the post.
  A safe height that the machine states is no reason to leave it out of the report.
- **How the steel of another setup stands here is not known**, so it is read as steel that turns with
  the work and as steel that stands still on the table. Its own mark is for its own setup. Steel that
  reaches across the rotary line cannot be judged by the swing, and counts.
- **The swing before an index is read** by the two clauses for the own fixtures (`index_swing`,
  `swing_standing`), with the fixture of the other setup as a guest. So one that stands further out than
  the tools reach asks too when the work or the head can meet it. Between a tilted cut and the next one no straight line gives the way: a fixture that stands over the
  clearance height counts there, at each distance.
- **The first turn of a rotary operation counts** as a path (#9993), for the mounted post and for
  each other one.
- **A script that is given at the post has the same yes.** It can put two setups in one file, and then the tool
  goes past a fixture that no mounted program comes near. Only then it is held for itself, with the words
  "select that post first", as #9876 does.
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
- An answer for one state of the cuts: it asked again after each new feed, and that is no one question.
- A version step of the file: the lost key only asks again.
- A proof from the settings of the document: see above.
- A proof from the program that is really written. It needs a second run of the post for each answer, a reader
  for the words of each mill post, and the place of the tool after each trip home and each tool change. It is
  too big for this release and can come later: it can only take needless questions away.
- A hold for the first rapid of a program for each high fixture: it would ask also where the fixture
  stands far from each cut.

**Limits.** A build with the same file version and without this check has neither the check nor the
notes that went. Most questions are needless, and a person who sees many of them can say yes with no look at
the machine. The text says that the fixtures "stand where Setup1 cuts, or close to it"
(https://github.com/NeoTech/Camcraft/pull/10402#issuecomment-8286962959), and not which of them only stand close. A
fixture further out than the tools reach is no question, also in a program that stops: an operator who moves
the axes that far has to look. The report names such a fixture by the height of the rapids that the document
states, and not after a stop that only the post writes.

**Cost to change later.** Small. The check is one module and one gate kind. Another field in the
mark needs a new prefix of the digest, and each stored yes is then asked again.
