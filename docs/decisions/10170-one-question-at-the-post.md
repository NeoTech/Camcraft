## #10170 - One question at the post for the fixtures of the other setups

**What was decided.** The maintainer chose one question for the whole setup, at the post. When a
fixture of another setup stands in the stock that a setup cuts, and a path of the setup meets it,
the post gate (`fixture_elsewhere`) holds the program and names each such fixture in one question:
are they all off the machine while this setup runs? A yes is one undoable command
(`ConfirmFixturesOff`), with one button in Issues, one MCP tool (`confirm_fixtures_off`) and one
option of `camcraft-cli process` (`--fixtures-off <setup>`). No has the same effect as no answer:
no program.

These points were open, and the writer took them:

- **The answer is a digest of the state**, on the setup: the solids of the named fixtures where
  they stand, the stock, and the paths with their pattern copies. The numbers are on the lattice
  of the paths, so a save and an open keep the answer. A name is not in the digest.
- **The file has one optional key and no version step** (`fixtures_off`). A build that does not
  know the key drops it. A build of this version then asks again.
- **A question waits for current paths.** While a path is missing or old, the post has that
  refusal, and an answer would not outlive the new path.
- **What cannot be judged counts.** A body that is no closed solid is read by its box. A body with
  no shape always counts. With no stock to read, the path alone decides.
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
- A version step of the file, so that an older build refuses it: the lost key only asks again.

**Limits.** A fixture that only touches the stock makes no question, also when a path runs out of
the stock into it: the decision counts a fixture inside the stock. An older build that opens a file
of this version has neither this check nor the notes that went.

**Cost to change later.** Small. The check is one module and one gate kind. Another state in the
digest needs a new prefix of the digest, and each stored yes is then asked again.
