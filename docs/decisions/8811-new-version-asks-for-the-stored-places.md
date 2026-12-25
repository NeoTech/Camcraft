## #8811 - A new version of a part asks for the places that its operations store

**Decided.** `UpdateModel` (a re-import, a linked update, a repair) with a changed shape gives a review note to each operation that stores a place on the part: "a new version of the part came after the places were given: check the places, and pick them again if they are wrong". The post names the operation and waits for **Mark reviewed**. The note is part of the same undo step, and it stays in the file. The operation can be in no pattern folder, in a folder of one copy, or in a folder with copies. In the last case it has this note and the direction note of #8636, and one review clears both.

**Which operations.** One rule, not a list of kinds: the operation holds a coordinate that a turn of the part changes, or that refuses the turn (`holds_place`, the test that #8412 uses for older files, with the tilted planes added). So a Drill, a Bore and a Thread with a hole list, a slot, a circle, a probe target and an indexed plane ask. A contour or a pocket with no stored point reads the new shape at the next generation and does not ask.

**Which source.** The operation cuts the part, a `FromModel` stock copy of it, or a stock that is no copy of a model. In the last case the places can only come from the part in that stock.

**Why not follow the holes.** A new mesh has no pose. A plate turned by 180 and a new plate with two other holes look alike to the program, and a hole of the same size can stand at the old place. A guess is silent in exactly the cases that the issue names (#8412 and #8636 dropped the same guess).

**The same shape again asks nothing** (its geometry signature is the same). A new version of a fixture asks nothing, except when an operation cuts the fixture itself: then it is the part of that operation, as in #8636.

**An edit does not clear the note.** An edit of a depth keeps the old place, and after a half turn a different hole can stand there. So only **Mark reviewed** clears it, also after a new pick.

**A pick that set the numbers of a Slot or a Probe** does not follow a SolidCraft name (#4213). Its numbers stay, so the operation asks now. Two pins of #4213 (`model_link`) said that it has no note; they say now that it has this one.

**Other new meshes ask too, on purpose.** A repair, thread callouts and a re-import at another chord change the facets, so they ask, as in #8636. The cost is one review click for each such operation.

**No salt.** No generator output changes. The change writes a review note only.

**Not covered.** A DXF profile on the top face of a `FromModel` stock: its operation cuts the profile, not the part.

**Dropped.**
- To ask only when a stored hole finds no hole of its size in the new mesh: silent for a tap drill and a clearance hole of one size that change places.
- To use the hard refusal of #8412 ("pick them again"): it needs a new list with other places, and most new versions keep their holes.
- To hold a Drill only: the slot, the bore and the thread have the same fault.

**Cost to change later.** Small: one file (`turn_places/version.rs`) and one call (`update_model/folders.rs`).
