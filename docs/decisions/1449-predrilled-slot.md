## #1449 - Pre-drilled entry on the Slot (third slice)

**Decided.** The Slot now reads "pre-drilled entry", as the 2D Pocket does.
The app hands the slot only holes that a Drill operation ahead of it in the
same setup made and that the prior stock PROVES open. The proof is the one
the Pocket uses (`predrilled_entry::proved_holes`): the hole is at least the
tool plus 0.1 mm a side, open down to the level's Z, and the drill's cone is
not counted. The generator takes the deepest proved hole inside the slot's
cutter-centre stadium. It splits the slot's one walk (rows, rounded turns,
wall lap) at the walk point nearest that hole, by the Pocket's law
(`predrilled::reseat`). The tail is cut first, forward. The head is cut
next, reversed, and entered again down the same hole. Each level that the
hole is open to is entered by a straight plunge down the hole. Each other
case keeps the asked entry and gets a named note:

- no drill ahead;
- a 3+2 posed slot;
- a full-width slot;
- no proved hole in the band;
- a level below the hole;
- a tool that is not centre-cutting;
- a round-floor slot (#4741).

The kind gate (`PREDRILLED_POCKET_ONLY`) now opens for the Slot too.

**Why.** The split point is the nearest point of the whole walk to the
hole. The short link from the hole to it can therefore cross no planned
move, and `predrilled::entry` proves that link again before it plunges. An
earlier draft of this slice linked the hole straight to the first row's
start. That link crossed the rows between them, and verify flagged it as
`Crossing` (a blocking warning). The split works on the walk's `Seg`s
(lines and arcs), so the rounded turns and the wall lap are kept as they
were.

**Dropped.**

- A diagonal lead from the hole to the first row. It crosses the rows,
  and verify refuses it.
- Starting the serpentine at the hole's row and going outward. The way
  back to the other wall crosses cut rows too.
- Pre-drilled entry on the round-floor slot. Its centre-line rows each
  dive on their own, so it is said by name and left owed.

**Cost to change.** The head runs reversed, so it is conventional where the
asked direction is climb. This matches what the Pocket's split already
posts. A later slice can keep the cut direction if it re-orders the rows
around the hole, with a lifted link between them. It changes only
`slot_predrilled::split`. The 2D Adaptive and the 3D roughing kinds stay
owed on #1449.
