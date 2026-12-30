## #10171 - A vise or a plate of CamCraft is steel for the check of another setup

**Decided, by the coordinator on the issue.** A vise or a plate that CamCraft made asks for a
review when a step puts it where a tool of another setup cuts, and no check of that setup reads
it. The post is held until the review. This changes #10060, #10111 and #10163, which left these
bodies out by the older decision #9881 ("a vise is no part").

**Why.** #9881 says whose places can move with a body. It does not say that a tool can go
through it. On `main` the strike check of Setup1 held a program because of the vise. A tag of
Setup2 took the vise away from that check, and the same program posted with no note.

**The steps that ask.** A tag, a move, a new size (`SetVise`, `SetPlate`) and an insert. The rule
is that of #10111: only what comes into the stock asks, and only an operation of another setup.
A vise or a plate of the own setup asks nothing at these steps: the strike check reads it.

**In a plain block, a move, a new size and an insert ask only where the tool goes.** The vise of
Setup2 holds the part where Setup1 still has raw stock. That is the usual second setup, and the
issue asks for no question when no cut of the first setup meets the vise. So an operation whose
path is clear of the solid asks nothing there. The body must be in its stock as well. An operation
with no path yet asks by the stock alone.

**In a casting they ask by the stock alone,** as a jaw of the user does. The scope of the
coordinator names that job (P4b: a plate in the casting, also when the tool is clear of it).

**What stays of #9881.** A vise or a plate is the part of no stock. No places move with it, no
pattern folder asks for it, and a paste does not read it as the part.

**A plate that the user imported and marked with a hole grid** (`SetPlateGrid`) is read as a plate
of CamCraft, by its mark. So it had the same gap, and it asks by the same rules now.

**A tag asks the setup that the body leaves.** A tag of a vise from Setup1 to Setup2 asks the
operations of Setup1. An operation of Setup3 never had a check that read this vise, so the tag
changes nothing for it.

**A tag also asks where the tool path meets the body.** A vise that holds the block only touches
it. A slot that runs out over the side of the block goes into its jaw, and the solid of the jaw is
not in the block. So the tag reads the path of the operation too, with the law of the post gate
for this one body (`turn_places::struck`, over `fixture_struck::op_hits_by`). The copies of a
pattern folder are read as well.
- It counts for each fixture, and for a body with no tag: a plain jaw against the block has the
  same gap at its tag.
- An old path is read as it is. A path that the law cannot judge asks.
- An operation with no path yet is asked only when the body is in its stock. No check held a
  program there before the tag.
- A tag asks for a vise in the stock also when the path is clear of it. The check for steel that
  is drawn inside the stock or the part held the post before the tag.

**Dropped.**
- To ask each operation of the setup that the vise leaves. The usual second setup would ask each
  time, and the issue forbids a question where no cut meets the vise.
- To ask at a move or an insert also when the body only touches the stock and the path meets it.
  There no check held the program before the step, and the rule for these steps is "comes into
  the stock" (#10111). A check at the post (#10170) can read it.

**One question too many is possible.** The vise of Setup2 can stand where a contour of Setup1 cut
the side of the part free. The tool was there, and the document cannot say that the vise came
later. Its insert, its move and its new opening ask that contour one time each. Tests of such
jobs confirm the review first now, and each refusal that they assert stays.

**Not in this change.** The casting that moves or turns onto a vise or a plate that stands still.
The reader of that step is new in #10169 (#10144), which is not on `main` yet.

**Cost to change later.** Small: `version.rs` and `struck.rs`, no stored field and no file format.
