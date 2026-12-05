## #5439 - 2D Contour ramp entry over an arc lead-in

**What was decided.** `contour_wall_ramp::zig_segs_onto` plans a zig-zag ramp over `lead` alone before falling back to `[lead, walk]` when `lead` is empty or cannot fit the drop within `MAX_ZIG_LEGS` (64). Both `wall_ramp` and `contour_bore::bore_entry` walk `Seg`s directly without the `0.05` mm `flatten` step, emitting `Seg::Arc` pieces as helical `PathBuilder::push_arc` moves (or straight chords when the XY chord is shorter than `MIN_ARC_CHORD`).

**Why.** Flattening `[lead, walk]` at `0.05` mm turned curved leads and arcs into hundreds of tiny `G1` chords and caused a ramp that fits in the lead-in's proved air to step onto the wall and cut into uncut stock. Emitting helical `G2`/`G3` moves keeps the exact arc geometry in `camcraft-cl` and lets posts that linearize arcs (`linearizeArcs = true`) chord them at the operation's tolerance. Measuring arc pieces by their chord-sum length at `p.tolerance` guarantees both helical and chorded ramp-angle checks stay within `ramp_angle`.

**Considered and dropped.**
- Flatten `lead` at `p.tolerance` and still emit `G1` chords: gives coarser straight moves than helical `G2`/`G3`, does not match the helical arc representation already used by `push_lead_down` and `push_zig_ring`, and still puts small block-rate controls through many short moves.
- Refuse a ramp when `lead` alone cannot fit within `MAX_ZIG_LEGS`: breaks short leads (`Lead::Arc { radius: 0.2 }`, `Lead::None`) that fit easily on `[lead, walk]`.

**Cost to change later.** Self-contained in `crates/motion/src/machining2d/contour_wall_ramp.rs` and the two `zig_segs_onto` call sites in `contour_bore.rs`.
