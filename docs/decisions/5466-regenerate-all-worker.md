## #5466 - "Regenerate all stale" runs on the background worker

**Chosen: step the batch one round at a time.** `RegenerateAll` runs in
rounds, and each round reads the results of the rounds before it (#145,
#153). So the batch cannot move to a thread as one job. `RegenerateBatch`
stages a round on the UI thread, the worker generates it, and the UI thread
lands it on the next frame. The world does not change between frames. The
whole batch goes into the history as one `RegenerateAll` at the end, so one
undo still restores it.

**Chosen: refuse a start while a generation runs.** A single Generate
writes the world. That write would make the next round of the batch stale.
The click shows a refusal with the reason. A queued single Generate waits
while a batch runs.

**Chosen: discard the batch when an operation changes during the run.**
`still_current` checks each staged operation before a round lands. If one
changed, nothing is written, and the status line tells the user to run it
again. This is the same rule as a single background Generate.

**Dropped: a check on `doc_version`.** A selection also increments it, so a
click in the browser would discard the batch for no reason.

**Dropped: one worker job for the whole batch.** The rounds need the world
between them, and the world stays on the UI thread.

**Kept:** with background generation off (tests, headless runs, scripts),
`RegenerateAll::new` runs synchronously, as before.

**Cost to change later:** low. `RegenerateBatch` is the only new type in
`camcraft-app`, and `RegenerateAll::new` uses it, so the two routes cannot
drift apart.
