## #9979 - The heights of the check of the shank and the holder are read on several cores

**What was decided.** At 99% of a 3D Finish or a 3D Pocket the program takes
the section of the part at each height at which the path cuts, and tests the
points of its outline against the shank and the holder. Several threads now
take the heights one by one (`plane_scan.rs`). The findings and their order are
the same for each number of threads:

- **The readings are shared, not merged.** Each band of each move has one
  reading that only goes up (nothing, an enclosure, stock, part). The threads
  raise it with atomic operations (`band_hits.rs`), so the order of the samples
  does not matter and no thread has a copy. The findings are made from the
  readings after the scan, on one thread, as before.
- **One invariant for sections that can not be sliced: any section that fails,
  before or during the read on several threads, makes the read of one thread the
  only answer.** All that the first read made goes, the shared sections too. Then
  one thread reads as the program did before, with no slab made first. It gives
  the refusal or the findings from before. Such a job is not faster. Four rules
  make the first read meet each failure that one thread would meet:
  - Many planes between two flat faces share the section of one of them. It is
    made before the threads start (`Rest::slice_slabs`), so no thread chooses the
    plane. When it can not be made, that is a failure and it is noted.
  - Each cut plane is read by an exact section of that plane. A view knows from the
    slab itself, not from its own cache, that a section only stands for the plane
    (`Rest::shares`).
  - The tip of a ramp in work is at a plane that the path does not cut at. In a view
    it has its own section. The section of its slab would hide a failure that one
    thread meets when it asks there first.
  - A thread can skip a disc that another thread settled by a later plane. It still
    asks the planes of the ramp of that disc.

  The first read may meet a failure that one thread does not. That costs time only.
- **The sections are shared** (`island_cache.rs`). A thread that asks for a
  plane that another one slices waits for it. The cache keeps its limit. Beside
  it each thread, and the job itself, may keep 1/64 of the limit alive. So 8
  threads can hold about 1.2 times the limit, and 64 threads about two times. The
  memo of the turning sweep has a limit now too, for each thread.
- **Rounds.** One thread reads the first 32 heights, so a small job starts no
  thread. Then each round has as many as were read before it, up to 1024.

**How many threads.** The verifier does not choose. The generation gives it the
number that its own parts may use (`camcraft_motion::parallel::threads_here`):
the thread pool of the program, or one thread for a job in a batch, where
other jobs use the other cores. The browser build has one. A caller that gives no
number has one.

**Why not rayon.** `camcraft-sim` does not depend on it, and scoped threads of the
standard library are enough: no new dependency.

**Dropped.** A copy of the readings for each thread, merged after the scan: its
memory is that of the moves times the threads. A lock on each read of a section:
the threads read the same sections all the time and would wait for each other.

**What it costs to change later.** The number of threads is one line in
`member.rs`. The round sizes and the shares move the cost only.
