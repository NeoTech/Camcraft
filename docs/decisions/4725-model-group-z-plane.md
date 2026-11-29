## #4725 - Align model group members to the setup Z=0 plane

**What was decided**

Group alignment is a staged viewport action and one undoable app command.
The command solves and builds every member `MoveModel` before it writes.
It refuses the whole action if the group or any member is invalid.

Each member keeps its exact stored rotation. The solver moves Z in the
chosen setup frame only. It therefore keeps setup-frame X and Y and moves
stock through the existing `MoveModel` command.

A support face must be a positive-area `FaceKind::Planar` feature at the
mesh's lowest posed Z. Its setup-frame normal has at most `1e-4` horizontal
sine error. The face and the global lower bound agree within `1e-4 mm`.
The face's own posed Z range also stays within `1e-4 mm`. This is the
strict placement scale already used for fixture mates, not the one-degree
WCS snapping band.

The Browser group action prepares a no-write preview. Every solved member
shows its setup-frame offset. Hidden members appear in the temporary scene
without changes to either eye state. Apply writes one `BatchCommand` history
entry. Cancel and Escape drop the preview.

Any document, active-setup, membership, group, undo or redo change clears
the staged command. A fresh command then validates against the new world.
The MCP command uses the same app command without a preview.

**Why**

A lower bound alone cannot prove that a model stands on a usable face.
A sloped or curved low point could sit below a horizontal face. A strict
planar lower face prevents a translation-only action from hiding geometry
below the setup plane.

The staged preview lets a user inspect all members, including hidden
members, before the atomic history write. The command reuses `MoveModel`
so stock follow, operation staleness, fixture-clash warnings and exact undo
do not get a second implementation.

**Considered and dropped**

- The one-degree WCS face tolerance was dropped. It accepts a visibly
  sloped face that cannot land on the setup plane by translation alone.
- A minimum vertex-Z solve without face topology was dropped. It accepts
  curved, tilted and missing lower geometry.
- Immediate application without preview was dropped. It hides the
  multi-model consequence until after undoable writes.
- A group transform component was dropped. #4596 keeps a group as Browser
  organisation only.
- Rotation, picked faces, stock-face alignment, group transform handles,
  quantities, copies, arrays, nesting and #4565 remain outside this work.

**Cost to change later**

Changing the support tolerance changes the safety boundary for geometry
placement. Reviewers must update the solver tests, the strictness decision
and the placement refusal text together.

Changing from prepared `MoveModel` commands requires a replacement proof
for stock follow, staleness, fixture warnings and exact undo. Changing the
preview lifecycle requires review of visibility, setup switching, every
history door and Escape.
