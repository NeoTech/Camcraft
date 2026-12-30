## #10163 - A jaw that is inserted into a casting asks as its import does

**Decided.** `InsertFixture` (the fixture library, the accessories and the jaw blocks of
a mod vise) and `InsertProfileFixture` read which operations cut a stock that the new solid is in.
Each one gets the note of a jaw that moved in, and the post is held until the review. An
undo takes the note away with the jaw.

**How.** The two commands ask `turn_places::tagged_on`, the function of the first import
(#10018), with the solid at its place and with its setup. So an operation with its places on
the part is asked too, for a jaw of another setup (#10060), and a later change of that rule
counts for an insert.

**A vise or a plate of CamCraft asks nothing.** Its move asks nothing either: it is the part
of no stock (`bodies::is_workholding`).

**A chuck is read with its open bores.** A chuck closes on the box of the drawn bar, and the flats of the two
stand in each other. That is no steel in the work (`chuck::open_shells`, #9034), so a chuck on its own bar asks nothing.

**Why.** No check of Setup1 reads a fixture of Setup2. On `main` the old program posted, and
a new Generate posted too, with the tool through the jaw.

**Considered and dropped.** A fixture of the setup that cuts could be silent, because its
strike check reads the fixture. The import asks there as well, and two answers for one jaw
are worse than one question too many.

**Cost to change later.** Low: one function, no stored field and no file format.
