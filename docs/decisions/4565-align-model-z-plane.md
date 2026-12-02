## #4565 - Model page: align one picked face to the active setup Z = 0 plane

**What was decided**

1. **One solver, one command, three callers.** `pick::model_plane::align_model_to_z`
   solves the pose. `AlignModelToZPlane` owns the solved pose and writes it
   through `MoveModel`. The Model page, the viewport preview and the MCP tool
   `align_model_to_z_plane` all use that solve. No caller has geometry of its
   own.
2. **The command holds a `MoveModel`.** `apply` and `invert` call the inner
   command. The stock-follow law, the stale operation stamps, the pose check
   and the fixture-clash warning are therefore `MoveModel`'s code, not a copy.
   `MoveModel::target()` is the one new accessor: it returns the pose as
   validated, so the alignment reports exactly the stored bits.
3. **The pivot is the model's bounds centre before the turn.** The turn is
   `p' = R (p - c) + c`, where `c` is the centre of the model's bounds in the
   setup frame. "The bounds-centre X and Y do not move" is read as: the point
   `c` keeps its X and Y. With placement off, `c` keeps its Z too. The centre
   of the NEW axis-aligned bounds can differ from `c` for a part that is not a
   box, because an axis-aligned box is not rigid under a turn. This is the
   same pivot as the viewport rotate rings (#2047).
4. **The shared readers of `pick::plane` are reused.** `datum_of` (one flat
   face, with the edge, vertex, curved, sketch, degenerate and no-area
   refusals), `shortest_arc` and the landing tolerance `LAND_TOL_RAD` became
   `pub(super)`. The face refusals of the Setups page and of this action are
   one text.
5. **A stored setup alignment `A` is an input only.** The solve runs on
   `A * L`. The result returns through `A^-1`. With no stored alignment the
   document pose is the setup pose, bit for bit (no `A^-1` round trip).
6. **The quaternion is normalised to a fixed point.** `MoveModel` normalises
   the rotation again. The solver repeats `normalize_quat` until the value
   does not change (at most four times), so the pose in the command, in the
   MCP reply and in the document is the same bits.
7. **The draft collects, then previews.** While "Pick a face" is armed, the
   viewport draws the model where the document holds it, so a click hits what
   the user sees. A valid face ends the collecting, and the preview pose
   replaces the drawn pose through the existing `world_verts::model_src` path
   and its pose-keyed vertex cache. No second mesh or entity exists.
8. **The solve cache key is the input.** The key holds the model pose, the
   facet allocation, the active setup, its stored alignment, the pick and the
   options (`crates/ui/AGENTS.md`, "Frame cost"). `doc_version` is not in the
   key. The draft counts its solves, and a test pins "a still frame solves
   nothing".
9. **A wrong click keeps the last valid face.** `pick::model_face_pick` checks
   a click without the solve. A refused click sets the reason on the page and
   on the status line and changes nothing else.
10. **The options show after the action starts.** Before "Pick a face" the
    section shows its title, the target line and the button. Face direction,
    placement, Apply and Cancel show while a draft exists. Apply is off with
    "no face is picked" until a face is there.
11. **A document without setups is permitted.** The solve then runs in the
    document frame, and the MCP reply has `"setup": null`. A setup name that
    does not exist is refused.
12. **The PR is a `feat`.** It adds a command and an MCP tool, so the commit
    type is `feat`, not `fix`.
13. **The tests joined two existing suites.** The solver and command tests
    are `tests/commands_undo/model_z_*.rs`, and the MCP test is
    `tests/mcp/model_align.rs`. No new test binary was added (AGENTS.md, "New
    tests join a directory suite").

14. **One collector owns viewport clicks.** `pick_collectors::activate` stops
    every incompatible collector when a pick action starts. It keeps the
    current action's resumable draft. The pick actions use this rule,
    including fixture locating, model alignment, boundaries, and WCS
    circle and anchor picks.

**Why**

The issue forbids `AlignPartToSetup`, because it stores one transform for all
parts. `MoveModel` already has the laws that the issue asks for. A wrapper
gives one undo step and no second copy of those laws.

**Considered and dropped**

- Two local clears between fixture locating and model alignment: they leave
  the other collectors inconsistent. The shared rule closes the review
  finding for all pick actions.
- A `BatchCommand` of one `MoveModel`: it adds nothing for one model, and the
  command could not report its setup and target normal.
- A new turn solver: `plane::shortest_arc` already has the antiparallel case
  and its landing proof.
- Keeping the centre of the new bounds in place: it needs a second pass over
  the facets, and it moves the pivot away from the one that #2047 uses.
- A preview while the draft collects: the pick ray reads the document pose, so
  a click on the previewed model would take a different face than the user
  sees.
- A copied preview entity: the issue forbids it, and it would enter the
  selection and the collision checks.
- Changing `layout_page_model`: the section is below the first screen of the
  long Model page at 1280 x 720. Its own layout test scrolls to it.

**Not done here (file later, as the issue says)**

- Align to the stock top or bottom, to a face of another model, to G18 or G19.
- Align several models as one group (#4725 has that work).
- A script verb. The MCP tool is the agent surface of this command.
- The hover outline of a previewed model still reads the document pose. It
  shows only when the pointer is over the model's old place.

**Cost to change later**

Low. The pivot rule is one line in the solver and two tests. The UI draft is
view state and is not saved in a project file.
