## #5322 - Keep the prior-stock reread within the reach law

**Decided:** The verifier rereads only the shank and holder warnings from
its reach law against the stock left by earlier operations. It appends
these results to the other laws' warnings afterward. The prior grid is
requested lazily when the reach law reports a shank or holder collision.

**Why:** The solid and undercut laws also emit `ShankHit`. A prior height
map cannot clear their collisions. In particular, a same-diameter shank
can meet an overhanging part while its holder stands above the prior
surface. A narrow undercut neck can likewise meet the roof. Both
convictions must remain.

**Considered and dropped:** Rereading the combined warning list loses the
origin of each collision. Filtering by `part` alone cannot distinguish
all laws. Disabling the reread for every model or undercut operation
would preserve safety but discard valid reach acquittals. Passing the
prior grid eagerly would compute it even when no reach warning needs it.

**Cost to change later:** A richer warning origin could replace the
isolated list. That change would touch warning producers, consumers and
pinning tests. The current change adds no dependency between crates.

## #5322 - Keep the conviction of a move that changes pose

**Decided:** The prior reread keeps each reach-law `ShankHit` on a cut
move that changes the held pose (the moves that the mid-turn sweep
reads). The sweep and the reread share one modal reading of the pose
(`sweep::turning_moves`).

**Why:** The mid-turn sweep skips a move that the reach law convicted
on the part, and drops its stock-only word on a convicted move. The
reread reads only the end pose. On a return home from a lean, an
acquittal erased the only report of a holder that swings through
standing stock (review 6202067224, reproduced).

**Considered and dropped:** Running the sweep again for each acquitted
move would keep more acquittals, but it needs the sweep's state in the
reread and costs more. Deciding the acquittal before the sweep would
reorder the engine's laws. Both are larger changes for a P3 refusal.

**Cost to change later:** A sweep rerun can replace the guard in
`acquit_reach_by_prior` without a change to its callers.
