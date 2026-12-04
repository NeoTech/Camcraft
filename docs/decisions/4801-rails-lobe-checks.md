## #4801 - The spiral sweep checks the seam and the wall join on the two lobes

**Decided.** The lobe sweeps of `crates/pathkernel/tests/laws/load_spiral.rs`
get all the checks of the other shapes: the last spiral ends on the seam of
the wall ring, and the join onto it is a stay-down link of no length. The
`Spiral::Lobes` kind, which skipped these two checks, is removed; the lobes
use `Spiral::Chains`. The checks hold at the loads 0.1, 0.15, 0.2, 0.25,
0.3, 0.4 and 0.5. At 0.35 and 0.45 they fail: the two lobes have no joined
level, and the join is a stay link of 1.4 mm and 1.6 mm through the band of
the wall ring. That breach is filed as #4852 and pinned by a known-fail test in the
`camcraft-motion` suite `kernel_laws` (`k3_lobe_join`), which asserts the
correct join and is red until #4852 is fixed. A green twin at the load 0.4
shows that the same pipeline ends on the seam where it holds.

**Why.** The skip hid the breach. The gate reads known-fail markers only in
the `kernel`, `motion` and `app` crates (`HEAVY_CRATES`), so the pin lives
in `motion`, which re-exports the pathkernel and can run its stages through
the public API. The first head of the PR pinned the breach with a green
test that asserted the wrong join; the review asked for a red test with the
marker instead, since a green test must not pin wrong output as a pass.

**Dropped.**
- A `known-fail` marker in `camcraft-pathkernel`: it is never checked, and
  its ignored test never runs. To add `pathkernel` to `HEAVY_CRATES` is a
  process change outside this issue.
- A green test that asserts the breach: it pins wrong output as a pass.
- A fix of the spiral in this PR: it is a change of the spiral algorithm,
  not a one-line bug.
- To keep the lobes out of the seam check with a comment: the check
  applies, and it finds a real breach.

**Cost to change.** When #4852 is fixed, the known-fail pin passes and the
gate fails: remove its marker in the fixing commit, and move 0.35 and 0.45
into `LOBE_LOADS` of `load_spiral.rs`.
