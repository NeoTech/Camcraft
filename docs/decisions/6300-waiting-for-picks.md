## #6300 - An operation that waits for its picks says so

**Decision.** A state word, "Waiting for picks" (`Word::Waiting`). A Drill,
Bore or Thread with no hole in its list, and no path made yet, no longer reads
"Never generated" or "Failed". The Browser row, the band, the Post window, the
Issues row and the pill say the word in an attention tone, not red. The Issues
button is "Pick holes", and it lands on the Holes row. A lathe Drill with no
list is no wait: it cuts on the axis of the part. A refusal on the holes reads
as a wait only while the list is still empty (read live); another refusal
stays "Failed".

**The post stays held.** The generation door, `OpStatus` and the post gate are
untouched. The Issues row stops the post, as the row of a path never made
does, and the Post window counts the operation with the refused ones. Other
operations generate on.

**Why.** A new operation that has nothing to cut yet is not a failure of the
user, and red told them they had broken something.

**Not here.** A Contour, Pocket, Slot or Circular with nothing picked. That
state exists only with a new operation that waits for picks, which is the
change #9553. The word and its tests are written for the hole kinds; the
other kinds need one line in `waits_for_picks` and one row in the field table
(`refusal_field::FIELDS`) when that change is in.

**Dropped.** A new `OpStatus` (it would touch the post gate and every reader of
the status). The word on the page only (the Browser and the Post window would
disagree).

**Cost to change later.** Low: one word and one helper. `Word::Waiting` is read
at each exhaustive match.
