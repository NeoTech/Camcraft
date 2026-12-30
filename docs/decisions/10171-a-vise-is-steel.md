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

**What stays of #9881.** A vise or a plate is the part of no stock. No places move with it, no
pattern folder asks for it, and a paste does not read it as the part.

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

**Dropped.**
- To ask each operation of the setup that the vise leaves. The usual second setup would ask each
  time, and the issue forbids a question where no cut meets the vise.
- To read the path at a move or an insert too. There no check held the program before the step,
  and the rule for these steps is "comes into the stock" (#10111). A jaw of another setup that
  only touches the stock stays silent there. A check at the post (#10170) can read it.

**One question too many is possible.** The vise of Setup2 often stands where Setup1 still has raw
stock. Its insert, its move and its new opening ask the operations of Setup1 one time each.

**Not in this change.** The casting that moves or turns onto a vise or a plate that stands still.
The reader of that step is new in #10169 (#10144), which is not on `main` yet.

**Cost to change later.** Small: `version.rs` and `struck.rs`, no stored field and no file format.
