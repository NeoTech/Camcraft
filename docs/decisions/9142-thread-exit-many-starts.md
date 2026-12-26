## #9142 - Thread: the default break-through is one pitch or a quarter of the lead, whichever is more

**What was decided.** A through hole with no stated break-through is run past
its exit by the larger of one pitch and a quarter of the lead. A stated
break-through is kept. When it is less than a quarter of the lead, the
operation has a note that says how much of the hole at its exit has no thread,
and the break-through that is necessary.

**Why.** In a hole the lead-in arc climbs a quarter of the lead before the
helix starts. The lead is the number of starts times the pitch. With more than
4 starts that climb is more than one pitch, so the helix started above the
exit: the last part of the hole had no thread, and nothing said so.

**1 to 4 starts do not change.** A quarter of their lead is not more than one
pitch, so their paths are the same.

**A note, not a refusal, for a stated value.** The operator states a short
break-through when something is below the part. The program is correct for the
stated value, and the note says what it does not cut. The note also comes with
1 start, for example at a break-through of zero.

**The deeper default is judged as before.** The tip that goes below the stock
gets the same note, and the fixture and table laws read the real path.

**Dropped.**

- To keep one pitch and add only a note: a default that does not cut the full
  thread makes each such job need a manual correction.
- A quarter of the lead for each start count: it changes the program of each
  through thread with 1 to 3 starts, for no gain.
- To start the helix at the exit with a flat lead-in: the tooth then does not
  follow its groove while it engages.

**Saved projects.** A Thread in a through hole with more than 4 starts and no
stated break-through takes a scoped salt in its stamp (`stamp_9142.rs`): its
saved path reads Stale one time. The note alone changes no move, so it takes
no salt: a saved operation gets it when it is generated again.

**Read at the tool tip.** The note ends with the words of #9122: its lengths
are read at the tool tip, the lowest tooth stands higher, and no tool record
has that height. The default does not add it, because it is not known.

**Cost to change later.** Low: `thread_exit_law.rs` has the default and the
note. A different default needs a new salt.
