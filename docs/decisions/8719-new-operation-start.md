## #8719 - A new operation starts on the part and the standing stock

**What was decided.**
- A new Face takes its depth per pass from its tool: half the diameter with
  an end mill, 2 mm with a face mill (an indexable body or a cutter that does
  not cut to its centre), never more than the flute length. A stepdown that
  the tool states for the material in force wins (the cutting-data rows seed
  after this one). A Face in one level (no stepdown) stays so.
- A new Face lays its rows along the side that needs fewer rows (a tie: the
  longer side). The choice is the key `rows` of the Face (`auto`); a project
  without the key means rows along X, as before, byte for byte.
- A new Engrave cuts 0.2 mm and a new Trace 0.3 mm below their top. The page
  shows "Top" and "Depth" for Trace, Engrave and V-Carve; the Depth edits Bottom
  Z on the top's own reference.
- A new Drill, Bore or Thread has its R plane the usual clearance over the stock
  that stands there (the plane of an earlier whole-top Face, else the stock top).
- A new Pocket, Adaptive, Offset, Circular and Slot take the first feature of
  the one part that the tool fits; a feature that the part lacks leaves the
  operation waiting for one pick, with a refusal on the Source row. A new
  Contour waits for its picks. The 3D Pocket, 3D Finish, Chamfer and Deburr
  take the one part. With no part, or several, the stock is kept.
- The ribbon's New picks the newest tool for which the part offers the kind its
  geometry.

- A document that holds an operation which waits for its picks must save and open.
  The file check that refuses an empty geometry selection lets an empty selection
  through only for the kinds that wait (Contour, Pocket, Adaptive, Offset, Slot,
  Circular); generation refuses such an operation by name ("no geometry is picked
  yet"). Every other empty or half-named selection stays a corrupt file. This is
  the one place where a stored-file check is loosened; the refusal moves to
  generation, so no path is made from an empty selection.
- The pins of the Face depth (`face_default`, `face_air`, the V2 Face parity cases)
  follow the owner's rule instead of 0.5 mm.

**Why.** The owner's trials of 22 and 23 Dec: a new operation that cuts the
stock outline, or air, is a cut that nobody asked for. The depth values are the
owner's answer of 23 Dec (3) and the provisional O11.

**Dropped.** The hole proposals of a new Drill, Bore and Thread and the outside
outline of a Contour belong to other changes. The line's even rows and rapid
entry of a new Face (`fitted`) and a Face that states its top are left out: main
stages a new Face from the stock that earlier operations left (#6549), and an
explicit top would stop that. The line's new Face hole law (`cut_air`) is not
taken: main keeps `lift`, the safe law.

**Cost to change.** Each value is one constant or one match arm in
`operation/face_step.rs`, `seed_part.rs` and `seed_model.rs`.
