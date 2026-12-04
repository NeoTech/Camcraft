# #4236 - the later kernel stages on the chain region of a trace

Side branch `side/path-kernel` (#4023). Follows decision 4 of
`docs/decisions/4176-kernel-guides-medial-trace-helix.md`.

1. **The entry and exit stage read a room along the cut.** The chain
   region has no area beside its curves. For a trace, the stage builds the
   band of `ROOM_TOL` (5 um) about the tool-centre path of the cut it
   plans (`ChainRegion::room_along`) and reads it as an area with only part
   walls, no air and no stock edge. So the entry is in air when the cut
   starts above the material top, else a ramp along the cut's own curve or
   an asked plunge. A helix does not fit in the band, and falls back to a
   named ramp. A lead in the plane and a lead-out arc are never proved, so
   the exit goes straight up with its named reason. Why: no material,
   part or air is known off the curve, so only the curve itself is proved
   room. Dropped: a room of a tool radius round the chains (it would claim
   room that the region does not know); a new `Ctx` with no region (each
   entry kind would need a second code path).

   The band alone does not make the rule: a pre-drilled hole on the curve
   gives a straight lead inside the band, and a lead-out arc of 1 um fits
   in it (review of PR #4651). So one guard, `entry/trace.rs`, holds the
   rule on the whole output. Each entry of a chain region (each try and
   the entry above the material top) must be an air, ramp or plunge entry
   with no lead, whose approach and descent stay on the curve; any other
   try is a named miss (`TRACE_ENTRY_MOVE`), kept in the notes or in the
   final refusal. Each exit of a chain region is a straight retract with
   the named reason `TRACE_STRAIGHT_UP`, before any arc is tried. Dropped:
   a filter on the list of kinds (it would not hold the rule on the output
   of a kind that changes later).
2. **The order stage keeps the chains as picked.** A trace has no
   material side and no start side. The stage keeps the order and the
   direction of the guide set, starts at the first point, resolves `Auto`
   to `Inside`, and adds the note `TRACE_KEEPS_ITS_CHAINS`: the asked
   climb or conventional direction is not applied, and the status line
   says so. Why: the side of a trace is its offset in the guide choice, so
   no rule can say which travel is climb. Dropped: the nearest-end walk of
   an area (it proves links against the area, which a trace does not have).
3. **The load stage reads a trace with no control, and refuses the other
   modes by name.** `LoadControl::None` reads the cuts over the stock round
   the swath of the curves and names each cut above the limit, as for an
   area. Constant engagement and trochoidal control change the curves in
   the area round them, so they refuse with `LOAD_NEEDS_AREA`. Dropped: a
   trochoidal slot along a trace (new behaviour, for its own issue).
4. **The link stage does not change.** It lifts between the cuts of a
   trace with the named reason `NOT_PLANAR_LINK`: no in-plane link is
   proved without an area. The link rule of the law kit holds with only
   counted lifts.
5. **The law kit reads the tool from the region.** `kit::run` and the L5
   and L6 checks take the tool radius from `KernelRegion::tool()`. The
   link rule reads stay links against the area; on a chain region with no
   stay link, the lift counts are the whole rule. A stay link on a chain
   region is still refused (#4406). The trace case runs the real stages
   through L1 to L7 and the link rule (`kind_trace.rs`), with an L7 record
   made by hand from the chains.
