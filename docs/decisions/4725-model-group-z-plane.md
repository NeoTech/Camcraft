## #4725 - Align model group members to the setup Z=0 plane

**What was decided**

Group alignment is an immediate viewport action and one undoable app command.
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

A strip of a curved wall is not a support face. The rule that tells a flat
from a strip is `feature::weld_keys` (#5890), the rule of a plain click. A
test of the smooth patch alone was dropped: it refused a flat bottom with
rounded edges.

A group whose members are all on Z=0 already is refused by name, thus no
empty undo step is made.

The Browser group action validates and solves all members, then writes one
`BatchCommand` history entry in the same action. The menu and Properties
page do not have an Apply or Cancel stage. Group-alignment Escape,
focus-loss and pointer-loss handlers do not exist. The viewport renders
only the committed document and the existing move-drag preview.

Hidden models stay hidden while the committed transforms change. The MCP
command uses the same app command, so the UI and MCP have one immediate
history boundary.

**Why**

A lower bound alone cannot prove that a model stands on a usable face.
A sloped or curved low point could sit below a horizontal face. A strict
planar lower face prevents a translation-only action from hiding geometry
below the setup plane.

The command reuses `MoveModel`, so stock follow, operation staleness,
fixture-clash warnings and exact undo do not get a second implementation.

**Considered and dropped**

- The one-degree WCS face tolerance was dropped. It accepts a visibly
  sloped face that cannot land on the setup plane by translation alone.
- A minimum vertex-Z solve without face topology was dropped. It accepts
  curved, tilted and missing lower geometry.
- The staged preview was dropped after user testing. The preview floor did
  not follow the offset models, and PointerGone or focus loss cleared the
  staged offsets. The models then snapped back below the grid. Immediate
  application keeps the displayed transforms equal to the undoable
  document state.
- A group transform component was dropped. #4596 keeps a group as Browser
  organisation only.
- Rotation, picked faces, stock-face alignment, group transform handles,
  quantities, copies, arrays, nesting and #4565 remain outside this work.

**Cost to change later**

Changing the support tolerance changes the safety boundary for geometry
placement. Reviewers must update the solver tests, the strictness decision
and the placement refusal text together.

Changing from prepared `MoveModel` commands requires a replacement proof
for stock follow, staleness, fixture warnings and exact undo.
Changing the UI action boundary requires a new proof that validation still
precedes every write and that one action still creates one history entry.
