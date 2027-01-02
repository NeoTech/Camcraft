## #10178 - A cutting row that changed only its material raises no running number

This continues `10046-tool-row-feed.md` (#10046, PR #10097).

**Decided.** A row of a tool's cutting table that goes to another material,
with its numbers as they were, states no new number. When such a row comes in
force, a speed or a feed of it that is above the running number is not loaded.
A lower number is loaded.

- A row counts as moved when that exact row is gone from the edited table.
  Another row can stand under its old material, so two rows that swap their
  materials in one edit are two moved rows.
- The speed and the feed load apart, as #10046 decided. Thus a moved row with
  a higher speed and a lower feed loads only the feed, and the running pair is
  then neither the row's pair nor the old pair.
- This also holds when the user never lowered the running numbers. With no
  stored `Unknown` row, that row is the running numbers, so the table cannot
  show if they were lowered. The low side is the safe one: the post refuses a
  Drill above the running feed. The user types the general feed to raise it.
- "Hold chip load" of the tool library: with that choice, an edit of only the
  speed of a row also writes a new feed into the row (`held_edit` in
  `recipes_held.rs`). The general feed follows that new feed, also up from a
  feed that the user lowered. This is correct: the user chose that the feed
  follows, and the editor shows the new feed of the row.

**Why.** A row of F115 that went from mild steel to stainless and back put a
general feed of F80 back to F115 although the user typed no feed, and the
refused Drill posted.

**Dropped.**

- To raise the number when it equals the `Unknown` row: that is always true
  for a derived `Unknown` row, and it is the case of the issue.
- To read a row as moved only when no row of its old material remains: a swap
  of two materials in one edit then puts a lowered feed up.

**Cost to change later.** Low: one function, `cutting_rows::loaded_by_edit`.
The project file does not change.
