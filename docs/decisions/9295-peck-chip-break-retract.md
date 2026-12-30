## #9295 - Drill, cycle Peck: a stated chip-break retract that the posted program keeps

**Decided.** The Drill operation gets one optional length, the chip-break retract (`chip_break_retract`,
millimetres in the file and over MCP). It belongs to the Peck cycle, and to Auto for the holes that Auto pecks.

- **None stated** (every older document, and the default of a new one): nothing changes. The chain shows the
  1 mm hop it has always shown, the hole keeps its cycle record, and each post writes the program it wrote
  before (G73 on the posts that have it), byte for byte.
- **Stated:** the generator makes the chain with exactly that hop. Verify, the simulation and the time estimate
  read the same moves. The hole is posted as the plain moves of its chain on every post, through the same road
  as the deep-hole pecking chain of #4095 (no cycle record reaches the script, the section carries
  `PARAM DeepPeckChain true`). So the posted hop is the stated one on each control.

**Why plain moves, for every post.** A canned chip-break cycle does not take its back-off from the program.
LinuxCNC's G-code reference gives G73 no word for it (the control fixes it); FANUC-style controls take it from
a machine parameter. A post can therefore not state the retract in a G73 block. The issue offers three ways
for each post: the control's cycle where it does the stated hop, plain moves, or a refusal by name. No shipped
post has a cycle word for the hop, so one rule serves all of them: plain moves. No shipped mill post refuses
a hole for its stated retract: the audit `chip_break_chain.rs` pins the list of refusing posts as empty for one
hole, and `mixed_chain.rs`, `shared_axis.rs` and the application suites `chip_break_9295/mixed.rs` and
`coaxial.rs` pin, for the hole lists they hold, that a post which writes an Auto job with no retract stated
writes it with one and cuts each of its holes. A post that refuses the document for another reason
(a lathe or EDM post on a mill job, a post with no manual tool change on the Picomax) refuses it either way.

**The hole boundary in a mixed section (found by the pre-review of the PR).** With Auto, one operation can hold
canned holes (Drill, Deep) and Peck holes. With a stated retract the Peck holes lose their cycle record, so a
canned hole can be followed by plain moves of another hole and no cycle record. The post engine read a canned
hole's chain properties (`ChainBottomZ`) up to the next cycle record, so the canned hole was given the deeper
bottom of the hole after it, and the two HEIDENHAIN posts, which check the cycle's depth against its chain,
refused the job. Decided: fix the boundary, not the checks. In a section that the dump marks `DeepPeckChain`,
a canned hole's chain also ends at the first cutting move outside its own column
(`camcraft_post::post::deep_chain::after`, the same strict column test as `hop_z`). A section with no mark is
read exactly as before, so no document without a chain hole can change. The same fault existed for the
deep-hole pecking group of #4095 at the level of the post engine (a hand-built stream with a canned hole before
a deep-group hole is refused by the HEIDENHAIN post on `main` too); no document reaches it there, because the
group needs cycle Deep for every hole of its operation. This boundary closes it for holes in different columns
only; holes on one axis need the rule of the next section. Dropped: a new word on the `CYCLE`
record that states where its chain ends (it changes the stream text of every program and the 1189 lines of
`cnc.rs`); loosening the two posts' depth checks (a guard is not loosened to pass a job).

**Holes on one axis (found by the second pre-review of the PR).** An earlier text of this file said that two
holes at the same XY can only be refused, never posted wrong. That was false. A post that has written a canned
cycle writes no move of that hole's column at or below R, because the control makes them. With the retract plane
at R nothing leaves the column between two holes on one axis, and a chain hole has no cycle record, so 12 of the
19 mill posts left the whole second hole out of the program with no message (the upper and the lower eye of a
bracket: a Drill, then a Peck with a stated retract). The two HEIDENHAIN posts refused the job at every retract
plane. Two eyes whose fitted centres differ by less than the stream's 0.001 mm were lost in the same way.
Decided: no hole is ever lost, and the rule is in one place, `camcraft_cl::cl::plain_holes`:

- A canned hole is posted as the plain moves of its chain too (its cycle record is withheld as well) when the
  hole right after it in the program is posted so and stands in the same column. It is read from the last hole
  back, so a run of canned holes on the axis is plain as a whole.
- A canned hole after the chain hole keeps its cycle: its own record tells the post that a new hole starts.
- One column is an XY less than two steps of the stream (0.002 mm) apart. Too wide costs nothing (the hole is
  posted as the moves its path shows), too narrow loses a hole.

What is lost by it, checked for each cycle that can stand beside a chain hole in one operation (one tool, so
only Drill and Deep): a Drill hole's moves are its cycle's, at the same feed. A Deep hole's chain feeds down from
R at each peck, where the control's G83 goes back at rapid: the cut and the full retracts are the same and it
takes longer; the two HEIDENHAIN posts and the five posts with no canned cycles write every Deep hole so on
`main`. The time estimate counts that feed. A dwell at the bottom IS lost, so a canned hole with a dwell in that
place is refused by name in the generator, with three ways round (dwell 0, no retract, an operation of its own),
and the page and the guide say so. The copies of a pattern can put two holes on one axis that one copy does not
have: the program gate asks the same check of the joined copies, so `verify` and each post refuse it with the same
words. The post dump holds the check too, as a counted warning that refuses the program, for a stream that puts
another cycle (a tap) there. The rule does not ask where the retract plane is. Above R (and
between the copies of a pattern) 17 of the 19 mill posts could keep the canned cycle and its dwell, because the
rise above R ends the column there; the two HEIDENHAIN posts could not. So the refusal of a dwell is wider there
than those 17 posts need. Accepted: one rule for every post and plane, and the ways round cost no hole. Dropped: an end-of-hole record that closes the canned group (a new
word in the stream and an edit in every shipped and every user post); withholding every canned hole of the axis,
also after the chain hole (nothing is lost there, so it would refuse a dwell for nothing); refusing the job (a
job that can be written needs no refusal).

**The way to the first hole (found by the third pre-review of the PR).** A post writes where a move ends, not
where it starts. With the clearance plane at R or under it, the generator's rapid down to R had no length and the
path builder dropped it, so the first block of the operation was the feed of the first peck. A canned cycle hides
that (its block states X, Y and R); plain moves do not. The Centroid mill post, a user's own post and five of the
six lathe posts then fed the tool slantwise into the part, out of the hole before or out of the tool change place,
and `verify` said ok. The other mill posts were right only because each writes a rapid to the start of the first
cut itself. Decided: the repair is in the path, so that it holds for every post, a user's own one too. When a
retract is stated, the path opens with three rapids over the first hole:

1. **To R.** This is the approach that `main`'s path has where the rapid has a length, and it is stated now where
   it has none (the approach law that the 2.5D generators have had since #697, `PathBuilder::approached`). So the
   way across the part, and what the checks of the first traverse read, stay `main`'s.
2. **Over R:** to the clearance plane, or to 1 mm over R where the clearance plane is lower than that.
3. **Back to R.**

The first rapid alone was the first repair, and it was not enough. A post leaves out a word that repeats the height
it believes the tool has, and that belief can be wrong. The Centroid mill post with `cycleRetract = G98` returns to
the initial level after a canned cycle. When the program has stated no height before that cycle (its clearance plane
at R or under it), the initial level is the tool change height, but the post believes R. It then left out the Z of
the one rapid to R and fed the next pecked hole from the tool change height: in the same operation (a sweep of
random jobs found it) and in the next operation with the same tool, whatever its clearance plane (the pre-review
found it). After the first rapid every post believes R, so it writes the height over R and then R, whatever it
believed before. The copies of a pattern and each setup carry the three rapids with them.

- **The cost:** two short Z blocks at the start of each operation with a stated retract, also where nothing was
  wrong, and also when Auto pecks no hole of it. They stand only at the start of the operation, not at each hole:
  inside it the height before each cycle is one that the program has stated.
- **The limits of the machine.** The height over R stays inside the two Z limits of the machine check: the end of
  the travel, and the length of the slide with the tool lengths of the whole setup
  (`operation::types::chip_break::opening_room`). So a job is not refused for these rapids as long as 0.01 mm (0.001
  in) is left over R. When the travel leaves less, the generator refuses the operation by name: lower the R plane,
  or clear the retract.
- **The slide refuses nothing at the generation.** Its limit depends on the paths of the other operations of the
  setup, and one of them can be out of date: a hole that was drilled too deep and is corrected already must not hold
  the first operation. Where the slide leaves less than 0.01 mm it sets no limit to the path, and the machine check
  judges the program when every path is new. A program with truly nothing left over R is held there, with the same
  two ways out.
- **A path that is older than its machine.** The machine can be mounted or changed after the path was generated, and
  another operation of the setup can reach lower later. The path can then go higher than the machine does, although
  `main` posts the job with nothing stated. The machine check refuses it, and the finding before the move says why
  and names the way: generate the operation again, or the two ways above where a new path does not fit either. It
  says so only where this height is what does not fit. The operation is not marked out of date instead: the slide
  depends on the other paths, and a stamp that takes the machine's limits would also mark each path that has room
  enough. Where `main` refuses the program for the slide too, the span that the check names is up to 1 mm longer than
  on `main`, because it counts this height.
- **Not covered:** a post that writes its moves as increments (G91). It writes the difference to the height it
  believes, so a wrong belief stays wrong. The shipped posts use G91 only to retract to a reference point, for a
  probe's move and for the helix of the Heidenhain post.
- **Dropped:** a seat in `centroid-mill.cps` (it repairs one post, and no user's copy of it); the rapids in every
  drill path (it would change programs with nothing stated); two rapids, over R and to R (the crossing to the hole
  would run at another height than `main`'s).

- **The deep-hole pecking group of #4095** has the same want on `main`. This PR leaves its programs byte for byte
  as they are; the same line repairs it in #9651, with the condition on a stated retract taken away.
- **Lathe posts** (a mill-turn machine). `main` refuses the canned cycle at such a clearance plane on Fanuc, Haas and
  Doosan Puma ("a face cycle is its section's first motion - approach the hole first") and on Tormach ("a feed move
  is the first motion after G30"), because nothing tells them where the tool stands. The path now makes the
  approach that they ask for. Sinumerik refuses for a word of its cycle (RTP not above RFP), and plain moves have no
  cycle. So all six post a stated retract. Up to R the approach is, block for block, the one that `main` writes for
  the same operation with its clearance plane over R: one G00 block to X0 and R from the index place on Fanuc,
  Haas, Centroid, Sinumerik and Puma, Z and then X on Tormach. No other approach was invented, and `entry.rs` pins the
  equality.
- **TinyG** with R and the clearance plane both exactly on the stock top: `main` refuses the job with nothing stated
  ("the first cutting move must start above the stock after the tool change; provide a safe rapid approach"), and the
  stated job posts, because the path now has that rapid. `main`'s TinyG post writes the same approach for a 2D
  Contour whose clearance plane is on the stock top.

The pins do not look for a depth anywhere in the program. `hole_reader.rs` reads the program back as the points
its cuts reach and takes the holes off that list one by one, so a depth of the deeper hole cannot stand in for
the missing one. A hole posted as plain moves must also be entered from a rapid over it: its first feed starts at its
own XY on R, and a place that the program has not stated since the last tool change or reference move is an error.

**Why an optional value and not a number with the default 1.0.** With a plain number, 1.0 would have to mean
"the control's cycle" to keep every old program, and then the page would state a 1 mm hop that the control does
not make. `None` says what is true: the control's own cycle. A stated 1.0 is a real 1.0 mm hop, as plain moves.

**Finding, not changed here (follow-up, not filed).** With no retract stated, the path shows a 1 mm hop and the
posted G73 makes the hop of the control (0.254 mm on LinuxCNC by its reference, a parameter elsewhere). That
difference exists on `main` today for every G73 post. This PR does not change it, because the program of every
old document must stay byte for byte; it gives the user the way out (state the retract). Whether an unstated
Peck hole should get a note on the path, or post as plain moves by default at a cut, is the maintainer's call.

**Refusals, by name, and where each is made.**

| Case | Command (create, edit) | Generator |
| --- | --- | --- |
| zero, negative or not finite | yes | yes (the Z-hole kernel's door) |
| under the posted resolution (0.001 mm; 0.0001 in = 0.00254 mm in an inch document) | yes | yes (the same door) |
| not less than the travel from the R plane to the hole bottom | no: the hole's bottom is not always known there | yes, at that hole (every hop would end at R: that is the Deep cycle) |
| a cycle other than Peck or Auto | yes, and the value is kept (the rule of the deep-hole pecking group; dropped: clear it silently in the same command) | yes |
| radial (cross) holes | yes | yes |
| a lathe (its axial drill) | yes | yes |

The last three are one check (`OpParams::chip_break_machine_refusal`) that the commands and the generator both
ask, so a stored operation that holds such a retract (a hand-edited file, or a machine changed after the
retract was stated) is refused with the command's words and the stated number is never replaced unread by
another chain's hop. `cross.rs` keeps its fixed hop; no lathe post is audited to write a chain of plain moves
(the rule of #4095). A file with such a value still opens, so that the value can be cleared; the operation
does not generate. Chosen over refusing the file at open (`stored_refusal`): the other bad stored values of
this record (zero, negative, too long, a wrong cycle) already open and are refused at generation. A machine
change makes no operation stale (with or without a retract), so a path generated on a mill stays cached after
the machine is changed to a lathe, as on `main`; the generator refuses at the next generation. Such a path does
not reach a lathe post: `lathe_voice::at_post`, the door that every post, preview and `verify` asks, refuses a
cached path with a stated retract on a lathe with the same words. With none stated the path posts there as on
`main`. The machine decides, not the post: a mill-turn's generator takes a stated retract, so its path posts.

**Path blending, not tested on a control.** Five mill posts write a blending mode by default: LinuxCNC
`G64 P0.025`, Tormach PathPilot `G64 P0.001` (its lathe post too), and Mach3, Mach4 and TinyG `G64` with no
tolerance. As plain moves the bottom of each peck is a reversal between a
feed and a rapid under that mode, and no run on a control shows how far it rounds the reversal. `main`'s deep-hole
pecking group is posted in the same way.

**Dwell.** The Peck cycle makes no dwell at the bottom: on `main` a Peck hole with a dwell posts `G73` with no
dwell word and its time estimate counts no dwell. A stated retract does not change that: the plain moves carry
no dwell. A dwell in a plain-move chain is #9298.

**Laws of the hop** (`crates/motion/src/drilling/chip_break.rs`): after each peck but the last the tool rapids
to `min(depth + retract, R)`. It never ends above the R plane, and it always ends above the depth it left. A
retract longer than the first pecks is not an error: those hops stop at R, as the 1 mm hop does today with a
short peck. The peck depths do not depend on the retract.

**Auto.** With Auto, a hole that Auto drills in one plunge or with the Deep cycle does not read the retract;
its cycle record carries none and it posts as before. Dropped: refuse a stated retract when no hole pecks (the
answer would change with the hole list, and Auto is chosen for mixed lists).

**Project file.** One new optional key, `chip_break_retract`, on the Drill parameters and on a cached cycle. It
is written only when stated. A document that states it (or holds a cached cycle that carries it) is written as
version 115, a conditional step above every other one, so that an older build refuses the file by its version
and never drops the retract and posts the canned cycle in its place. A document that states none keeps the
version and the bytes it had. The number must be above the highest of `main` at the merge; #9690 has 116.
Whoever merges later renumbers.
The cut recipe library has the same step: a library with a recipe that states the retract is version 4, so an
older build refuses it, and every other library keeps its version and its bytes. Both ask one function,
`ParamsDto::states_chip_break_retract`.

**Page.** One row "Chip-break retract" in Passes, under "Dwell at bottom", drawn for Peck and for Auto, and while
a retract is stated on another cycle, so that it can be cleared there. With none stated, "Control: set by the
control" stands in the field's place, as "Pierce height" on the plasma page does for a height that the controller
sets. A click states 1 mm, the hop that the path showed, so taking the value over changes nothing in the path; the
number is the app's (`AutoField::ChipBreakRetract` of the seed law of #6888), and `list_operation_types` publishes
it. The fact line of the folded card says a stated retract. With Auto, a stated retract and a dwell the row has a
short mark. What it means is hover text, and the generator's refusal is in the Issues card (`docs/ui/design.md`).
Dropped: a switched group around the one field (the first form of this PR). On `main` a switched group holds a
feature of several rows, and one optional value is one row (the page form of #9320).

**For the siblings.** The record is a struct (`camcraft_cl::cl::ChipBreak`) on the operation, on the kernel
parameters and on the cycle, so #9296 (peck reduction and minimum) and #9297 (full retract after a depth) can
add their numbers to it without a new field at each construction site. #9298 (a dwell in a plain-move chain)
is not touched: the Peck cycle still carries no dwell.

**Cost to change later.** Low for the number itself. The file key and the version step are the lasting parts:
renaming the key needs a migration.
