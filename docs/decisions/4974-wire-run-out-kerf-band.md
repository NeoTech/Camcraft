## #4974 - Wire EDM run-out: the kerf band beside the line

**Chosen.** The run-out (and the threading line) is judged as a band one kerf
offset wide on each side of the wire centre. The band is judged along lines
parallel to the wire centre: the two rims, the line through each stock
outline point inside the band, and the line midway between each neighbouring
pair. On each line, a piece that does not hold the line's start may not enter
the stock by more than `EDGE_TOL`. A hit is the new refusal "the wire's kerf
beside the run-out ... closer to the run-out line than the kerf offset".

**Why.** The wire centre line alone does not see a body beside it. Stock in
the band has outline points at two offsets, or it crosses a rim. So a midway
line always passes through its inside. No fixed line spacing is needed, and a
sliver thinner than any spacing is seen. A face exactly one kerf offset away
has depth 0 on the rim line and still posts.

**The stock that the run leaves is not judged in the band.** The piece that
holds the start of a band line is the kerf at the run's end. A slanted stock
edge puts a wedge of the same stock into the band, and that wedge is the cut
itself. A depth limit cannot tell this wedge from other stock, so the band
lines keep no depth limit for it. The centre line keeps its limit (`PastEnd`).
The exemption applies only when the band line starts in the stock that the
run leaves: the sideways step from the run's end to the line's start crosses
no stock edge. If the step crosses an edge, the line starts in other stock:
a second body past a slanted edge, or a wall of the same body along the
run-out line. Then the lead piece is judged like each other piece. The
review of PR #4981 found these two cases (probes A and B); each has a pin.
Dropped: an exemption for each lead piece. It passed the two cases.

**A cap, refused by name.** More than 512 stock outline points inside one
band give the refusal "too many to judge". Each point adds two lines, and
each line reads each stock edge. The cap bounds the work on a degenerate
outline. A refusal is safe; a pass without a check is not.

**Dropped.**
- A distance check (each point of the centre line at least one kerf offset
  from the stock). The wire is always closer than that to the edge that it
  leaves, so each plain cut-off would be refused.
- Evenly spaced lines across the band. A sliver between two lines passes.
- A polygon intersection of the band with the stock. It needs a rule for the
  stock that the run leaves, and it adds more code than the line check.
