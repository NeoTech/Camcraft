## #5035 - Measure the gap between selected segments

Refuse a proper crossing or a gap at or below the kernel tolerance between
nonadjacent segments. Check each endpoint against the ends of the other
segment. For a point that projects between the ends, compare the magnitude
of the cross product to the tolerance times the segment length.

On the Fig8 wall shadow, the nearest endpoints differ by 0.000001 mm on
each axis. Their diagonal distance is about 0.000001414 mm. The old
coordinate bounds included both endpoints and caused a false refusal.
Changing the line tolerance alone would still count some diagonal gaps
as touches. Simplifying the wall outline would change the input geometry.

The shared `segment_gap` reconstructs the projected point. On a 300 mm
segment, rounding its position can put a point exactly at the tolerance
outside it. The cross product compares the perpendicular distance directly.

A different distance rule would require a change to the region law test
and another check of the Fig8 pocket on the combined tree.

### Port to main

The fix above merged only to `side/path-kernel` (PR #5093). The final
side-to-main PR #5332 has conflicts, and **Path kernel on main** sends
new path-kernel work straight to `main`. Main still had the old
coordinate-bounds test, and the new region law
`selected_segments_meet_within_the_kernel_distance` fails on it. So the
same commit is cherry-picked to `main`, unchanged, with this note. A
later merge of the side branch then meets identical hunks in
`selection.rs` and `region.rs`; only this file differs, and the `main`
side of it is the one to keep.

Dropped: waiting for #5332. It has conflicts and no date, and the false
refusal is on `main` now.
