## #8636 - A new version of a part asks for the direction of its pattern folders

**Decided.** `UpdateModel` (a new version of a part, a re-import, a linked update, a repair) marks a pattern folder as turned when two things hold: a member of the folder cuts the part, or a `FromModel` stock copy of it; and the new shape is not the old one (its geometry signature differs). The mark is the one of #8412: the folder gets `direction` in the file, the member gets the review note "check the direction of the copies", and the post waits for **Mark reviewed**. The mark is part of the same undo step. A folder that writes no copy away from copy 1 asks nothing, as after a turn.

**Why.** A new version can hold the shape turned. Copy 1 follows the new shape and the direction of the copies stays. On `main` this posted with no note: the version turned by 180 put the hole that was at X-20 at X20, and the program drilled X-20 and X100. A turn of the part in the setup or a move of the model asked (#8431); a new version asked only in a folder that had been turned before.

**Other new meshes hold too, on purpose.** Every `UpdateModel` with a changed facet set asks for a folder whose member cuts the part: a repair (`RepairModel`), thread callouts (they replace the modeled threads), and a re-import at another chord (it changes the curved-face facets and the facet count in the signature). No turn is possible there, so the extra review click is a conservative hold, not a bug. Identical meshes (exact, reordered or float-noisy) do not hold.

**A turn cannot be read from a new mesh.** A new mesh has no pose: a turned plate and a new plate with other holes look alike to the program. So each new shape asks, also one that only moved or that only gained a hole. The same shape again asks nothing.

**No salt.** No generator output changes. The change writes the folder state and the review note only; each toolpath and each program after the review is the same as on `main` (probe of the PR: 40 cases, head and main byte-identical after the review).

**Dropped.**
- To guess the turn from the bounding box or from the holes: a half turn keeps the box, and a symmetric part keeps the holes. Silent in exactly the cases that the issue names.
- To keep the behaviour of `main` and document it: the post drills beside the holes with no note when the copies are features of one part.
- To mark each folder of each setup at each update: a part that no member cuts does not move a copy.
- A second note text for a new version: the note of #8412 already says what to check; one note keeps one review.

**Not covered.** An edit of a DXF profile that holds its shape turned: a profile is not a model and does not go through `UpdateModel`. A fixture that is updated while a member cuts it: it asks, as any other cut model.

**Cost to change later.** Small: one function (`update_model/folders.rs`) and one filter (`turn_places/pattern.rs` `cutting`).
