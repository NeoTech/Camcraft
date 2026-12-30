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
- **The one choice that depended on the order is made before the scan.** Many
  planes between two flat faces share one section, the one of the first plane
  that asks. These sections are now made first (`Rest::slice_slabs`).
- **A section that can not be sliced** gives a refusal that names one such
  plane. Threads can meet different ones, and a section that stands for its slab
  can be in the shared cache at a plane that can not be sliced itself. So a scan
  that meets a failed plane drops what it read, the shared sections too, and one
  thread reads again as the program did before, with no slab made first. The
  refusal is then the one from before, with each number of threads. Such a job
  is not faster, and up to the failed plane it is read two times.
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
