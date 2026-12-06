## #1449 - A typed pre-drilled entry point on the 2D Pocket, only with the choice "the hole exists"

**What was decided**

- The 2D Pocket takes one typed entry point: `links.approach.predrilled_point`
  with `x`, `y`, `diameter`, `bottom_z` and `hole_exists`. In the code it is
  `Approach::typed_hole: Option<TypedHole>` (`camcraft_motion::approach`).
- The point is refused by name when a command is created
  (`OpParams::typed_hole_refusal`, read by `named_refusal` and `is_sane`):
  - on a kind other than the 2D Pocket;
  - without pre-drilled entry (`links.approach.predrilled`);
  - with a number that is not usable (not finite, a diameter of 0 or less);
  - without the explicit choice `hole_exists: true`. The refusal names the
    point and the choice.
- With the choice, the generator checks the hole as it checks a drilled hole,
  and each failure refuses the operation with the numbers. No path is stored.
  - Width: the diameter is at least the tool diameter plus 0.1 mm on each
    side (`predrilled_entry::CLEARANCE`, the same constant).
  - Region: the centre lies inside the region that the pocket cuts.
  - Depth: `bottom_z` is at or below the deepest cut of the generated path.
  - A 3+2 posed pocket refuses the point by name.
  - "Do not touch": the cutter centre at the point, for each tip height from
    the pocket bottom to the clearance height, lies outside the keep-out of
    the protected items (`predrilled_typed::clear_of_avoid`, the same
    `keepout_region` and `AVOID_PAD` that the pocket planner subtracts).
    Review of head `e001d2462`. Dropped: let the planner keep the asked
    entry with its note "no hole ... lies where the cut can leave it". That
    is safe, but the user typed a hole in a place that the user also marked
    as protected, and the two words contradict each other. A refusal names
    the contradiction; a note beside a helix hides it.
- A hole that passes joins the proved holes of the drills ahead as one
  `PreHole`. The motion crate is not changed: the cutter-centre area, the
  level law and the centre-cutting rule of the pocket decide each plunge.
- The path carries one note that names the point, its numbers and that it
  "rides the user's choice". The note "no drilling operation ahead ... the
  asked entry stands" is left out when a typed hole is used, because it is
  then not true.
- The stamp writes the point (tag `0xDB`, only when set). An edit of the
  point makes the cached path stale.
- The verification, the rapid-in-stock law, the plunge law and the post are
  not changed.
- A cut recipe that holds a typed point is refused as saved geometry
  (`has_saved_geometry`), as a recipe with picked start points is. The point
  is a source XY, and "the hole exists" is the user's word for that one
  operation, not for each operation that the recipe makes (review of head
  `0914d0f0c`). Dropped: apply the recipe and remove the point. The user
  then gets a pocket without the entry that the recipe held, and no word of
  it.

**Why**

- The issue asks for it: "a typed point with no drilling behind it is
  allowed only with the user's explicit 'the hole exists' choice".
- A refusal at the door without the choice is the stricter reading. The
  alternative, a note and a fallback to the helix, drops a typed point
  silently for a user who reads only the path.
- A drilled hole that is too narrow or too shallow is left out with a note,
  and the helix stands. A typed point gets a refusal instead. The user typed
  the numbers, so a wrong number is an error of the input, not a state of
  the stock. The issue text is "otherwise refused by name with the numbers".
- `x`, `y` and `bottom_z` are world coordinates (the model's frame), the
  frame of the other picked points and of the region check. They are not the
  work coordinates of the setup: with a WCS origin at world (5, 0, 20), the
  point X0 Y0 posts as `X-5. Y0.`. The review of head `0914d0f0c` found that
  the first text said "work coordinates"; the text was wrong, not the code.
  A conversion from WCS values was dropped: the region and depth checks and
  the stamp read world values, and a second frame is one more place to mix
  them. `bottom_z` is an absolute world Z. The issue says "depth". A depth needs a datum (the stock top, the model top or
  the top of the cut), and a wrong datum gives a plunge into solid. The levels
  that the hole serves are absolute Z values, so the hole states the same
  quantity. A drill-point cone is not modelled: the field is the Z to which
  the hole has its full diameter, and the doc comment says so.
- One point, not a list: `Approach` and `ApproachDto` are `Copy`. A list
  drops `Copy` in two crates and changes many call sites. One point is the
  small slice.
- What the plunge is for the checks: the stock simulation shows no hole. No
  code acquits the plunge by the stock ahead. The verification reads it as a
  feed plunge of a centre-cutting tool into solid, one stepdown deep, at the
  plunge feed. That move is already legal (the Plunge entry makes it). So a
  typed hole that is not there gives a plunge into solid at the plunge feed
  by a tool that can cut it, not a rapid into stock. A tool that is not
  centre-cutting keeps its asked entry (the existing rule of
  `machining2d::predrilled`).

**Considered and dropped**

- A depth below the top of the cut: dropped for the datum reason above.
- The choice as a separate flag `links.approach.predrilled_hole_exists`:
  dropped. The choice belongs to one point, and a later list of points needs
  one choice for each point.
- A proof against the stock simulation: not possible. No operation of the
  program makes the hole.
- A note in place of the refusal for a narrow or shallow typed hole: dropped
  (see Why).
- A change of the plunge law to refuse the typed plunge "at the post": not
  done. The issue says that the checks stay on, and this PR changes none.
- The migration of a retired Pocket with the Adaptive strategy
  (`pocket_adaptive_migrate.rs`) is not changed. Such a file can hold the
  new key only after a hand edit. The door of the 2D Adaptive then refuses
  the point by name at the next edit. PR #5477 changes the same lines.

**Interaction with open PRs**

- PR #5477 ("pre-drilled only") refuses a pocket with no proved hole before
  the typed point is added. After the two PRs merge, a pocket with
  "pre-drilled only" and only a typed point is refused by name. That is the
  strict result: a typed hole is not a proved hole. A later change can
  decide if the choice "the hole exists" counts for "pre-drilled only".

**Owed (not in this PR)**

- The UI fields in the group "Entry positions (pre-drilled)".
- The marking "typed, the hole exists" in the setup sheet (PR #5487 is not
  on `main`) and in the operation summary.
- More than one typed point; a typed point on Slot, 2D Adaptive and 3D
  Pocket; a hole in the model; carried stock.
- A row in `docs/decisions/README.md` (left out: the open PRs of this issue
  add rows at the same place).

**Cost to change later**

- Small. The rule is in `crates/motion/src/approach/typed_hole.rs` and
  `crates/app/src/operation/predrilled_typed.rs`. A list of points changes
  the field type and the `Copy` derive of `Approach` and `ApproachDto`. The
  project key `predrilled_point` then needs a reader for the one-point form.
