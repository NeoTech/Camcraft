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
