## #8636 - A new version of a part asks for the direction of its pattern folders

**Decided.** `UpdateModel` (a new version of a part, a re-import, a linked update, a repair) marks each pattern folder of each setup as turned when the new shape is not the old one. This is the rule of a turn of a model (#8412, `Changes::model`), also for a fixture (#8605): a tagged body can be the part, so its new version asks; only a vise or a plate that CamCraft made and that no operation cuts asks nothing. "Cuts" is the rule that the load reads (`turned_exempt`, #8927): the operation names the fixture, or a stock that is made from it, also the stock that a later setup takes over (#8878) and the stock under a DXF profile. The old shape is the one of the model and the one of each `FromModel` stock copy of it: a copy can hold another shape than the model of its name (#7475), and the update writes the new mesh into it, so the update asks when any of them differs (geometry signature). The mark is the one of #8412: the folder gets `direction` in the file, the member gets the review note "check the direction of the copies", and the post waits for **Mark reviewed**. The mark is part of the same undo step. A folder that writes no copy away from copy 1 asks nothing, as after a turn.

**Why.** A new version can hold the shape turned. Copy 1 follows the new shape and the direction of the copies stays. On `main` this posted with no note: the version turned by 180 put the hole that was at X-20 at X20, and the program drilled X-20 and X100. A turn of the part in the setup or a move of the model asked (#8431); a new version asked only in a folder that had been turned before.

**Other new meshes hold too, on purpose.** Every `UpdateModel` of a part with a changed facet set asks for each folder: a repair (`RepairModel`), thread callouts (they replace the modeled threads), and a re-import at another chord (it changes the curved-face facets and the facet count in the signature). No turn is possible there, so the extra review click is a conservative hold, not a bug. Identical meshes (exact, reordered or float-noisy) do not hold.

**A size edit of a fixture that can be a part holds too, on purpose.** A changed size of an accessory, a mod-vise jaw or a profile fixture builds a new mesh through `UpdateModel`, so it also asks for a review of every pattern folder, also when no operation cuts that fixture: each of them can be the part (#8605). The edit can turn the shape: a profile fixture takes a new outline and a new axis, so a bar along X can become the same bar along Y. An operation that cuts the fixture can also be out of the folder, or on the clipboard, at that time. A turn of the same body asks each folder for the same reasons.

**A turn cannot be read from a new mesh.** A new mesh has no pose: a turned plate and a new plate with other holes look alike to the program. So each new shape asks, also one that only moved or that only gained a hole. The same shape again asks nothing.

**No salt.** No generator output changes. The change writes the folder state and the review note only; each toolpath and each program after the review is the same as on `main` (probe of the PR: 105 cases, head and main byte-identical after the review).

**Dropped.**
- To guess the turn from the bounding box or from the holes: a half turn keeps the box, and a symmetric part keeps the holes. Silent in exactly the cases that the issue names.
- To keep the behaviour of `main` and document it: the post drills beside the holes with no note when the copies are features of one part.
- To mark only the folders with a member that cuts the part now (the first form of this PR): an operation that was out of the folder during the new version came back with no note, and so did the part's member of a folder that held only a member of another part then; the post put the copies at the old places (pre-check of the PR). The folder remembers the new version whatever its members are, as it remembers a turn; the cost is one more question for a folder of another part, as after a turn.
- To ask nothing for each fixture (the second form of this PR): a part that is tagged as a fixture turned in its new version with no note, the gap that #8605 closed for a turn.
- To compare the new mesh with the model only: a `FromModel` stock copy that holds another shape changed with no note.
- A second note text for a new version: the note of #8412 already says what to check; one note keeps one review.

**Not covered.** An edit of a DXF profile that holds its shape turned: a profile is not a model and does not go through `UpdateModel`.

**Cost to change later.** Small: one function (`update_model/folders.rs`) and one list (`turn_places/pattern.rs` `each`).
