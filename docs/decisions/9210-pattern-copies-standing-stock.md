# Each copy of a pattern folder is judged against the stock beside the own block (#9210)

**Decision.** The clause of #9175 (`operation::standing_path`) reads the sections that
the post writes (`posting_pattern::placed_sections`), not the operations. Each enabled
copy goes through the standing stock at its place, in the order of the post: by tool or
by part. Its cut is taken away before the next one is judged. The refusal names the copy
as the travel and fixture check does: "operation Slot1 copy 2 (Pattern1)".

**One refusal for each copy.** A folder can be repaired by one copy that is switched off,
so each copy in the way is named. A copy that is off is not judged and cuts nothing, also
when it is copy 1.

**The rapids between two copies.** In a folder by tool, one section cuts all copies, and
the post links them at the clearance of the operation. Such a link can cross the standing
stock when no copy does. The clause judges the same moves: it takes them from
`cl::transform::copies`, which joins the copies for the post.

**A thin tool on a large stock.** `square_distance` measured to the corners of a column
and to the ends of the chord. A tool with a radius below a quarter of a column could go
through the column and be far from each of them. A chord that crosses the column is now at
distance 0.

**The "not judged" line** of a folder now says that the copies are checked against the
stock beside the own block. The rest of the stock and the model stay not judged (#3013).

**Not covered.**
- The stock that the clause starts from is the one of the program simulation. It cuts the
  folders of the setups before at copy 1 only. The cut of another copy there is not taken
  away: more stock, never less. A copy 1 that is off is not cut there (#9101).
- The way between two sections, for example between two copies in a folder by part. This
  clause does not read it. The law of the first traverse (#9164) holds the post when the
  clearance is under the standing stock.

**Dropped.** To change `placed_sections` so that it gives the number of each copy: it has
another reader, and the shift finds the number.
