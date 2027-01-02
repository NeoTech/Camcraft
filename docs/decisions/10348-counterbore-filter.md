## #10348 - The Detect holes filter reads the counterbore for a Bore only

**Decided.** With a diameter filter, a Bore operation keeps a counterbored
hole when its narrow diameter or its counterbore diameter is in the range.
A Drill and a Thread still read the narrow diameter only. When a filter
leaves no hole, the refusal says so and lists the diameters that the filter
reads for that kind of operation.

**Why.** A Bore stores the counterbore ring, so its diameter is the one that
the user filters for. A Drill and a Thread store the narrow hole: a filter of
11 mm would fill them with 6.5 mm holes, and a refusal that lists 11 mm would
send the user to a filter that is refused again.

**Dropped.** The counterbore diameter only, for a Bore: a filter on the
narrow diameter works today and would stop.

**Cost to change later.** Low: one function, `hole_filter::bore_keeps`. No
file format holds the filter.
