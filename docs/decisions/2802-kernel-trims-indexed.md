## #2802 - KernelTrims: indexed lookups over a face's uses, and the read's stop token in each loop

**What was decided.** `KernelTrims` (crates/kernel/src/solidcore_trims.rs)
builds each lookup over a face's uses once (new module `solidcore_trims/uses.rs`):
- the bare edges come from a binary search of the sorted bare uses and a
  seen flag for each edge;
- the read-back edge positions are in a hash map;
- the edge use counts for the `once` search are one pass;
- the made uses are in two hash maps, one by (edge, way round) and one by
  edge.

Each map keeps the first entry for its key, so the same uses are picked
as by the old linear scans. Each loop over the uses polls the kernel's own
stop token (`Kernel::cancel`, which `read_step` sets for the whole read).
A cancelled read refuses the face in the kernel's own wording: "operation
cancelled in solidcore_trims::<loop>".

**Why.** The issue lists the quadratic scans and the missing stop as owed
work. No signature changes: the trims already hold the kernel, and the
kernel already holds the read's token.

**Measured** (release, `cargo test --release -p camcraft-kernel --test
step_trims_many_uses -- --ignored --nocapture many_uses_read_time`, a
rational cylinder face built in code with M top and M bottom arcs and a
seam used twice; uses = 2M + 2):

| M | before | after |
|---|---|---|
| 32 | 19.1 ms | 19.0 ms |
| 128 | 57.2 ms | 57.3 ms |
| 512 | 204.6 ms | 204.8 ms |
| 2048 | 822.4 ms | 812.6 ms |

The time grows about linearly before the change too (43x the time for 64x
the uses). At these sizes the kernel's own trim making costs more than the
scans did. **No speed-up was measured.** The index work is kept as the
owed bound for faces with far more uses.

**What the pin does not cover.** `a_cancelled_read_stops_the_face_trims_by_name`
cancels the token before the call, so the first poll (in `sheet`) refuses
it. The pin shows that the trims read the token and refuse in their own
name. It would pass with that one poll alone. The polls in `cover_gaps`,
the index builders and the per-use result loop are not pinned. A token
that cancels after a count of polls cannot pin them either, because the
kernel's own routines poll the same token an unknown number of times. On
the base commit, a cancelled read was already refused, but only once the
kernel reached its own loop (`SurfaceCache::subdivide_to_tolerances`).

**Fixtures tried.** The rational cylinder in the test reads on the base
commit. The record refused a closed-form `Circle` edge and a closed-form
`Cylinder` surface without their NURBS forms, so the fixture holds its
arcs and its surface as rational splines.

**Dropped.**
- A cap on the uses of one face with a refusal: the indexed lookups make
  it unneeded.
- A new `CancelToken` parameter on `KernelTrims`: the kernel already
  carries the read's token.

**Cost to change later.** Small: the lookups are private to the module.
