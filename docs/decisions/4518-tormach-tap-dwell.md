## #4518 - Tormach mill post writes the tap dwell as P on G84

**What was decided.** `tormach.cps` writes `P<seconds>` on the `G84` block
when the cycle record states a dwell above 0. The dwell is part of the
cycle signature for `G84`, so a tap with a different dwell opens a new
`G84` block and does not ride the open modal `P`. A tap with no dwell
posts as before, with no `P` word.

**Why.** PathPilot accepts an optional `P` (seconds) on `G84` (Tormach
"PathPilot Post Processor Guidelines", the `G84` row; LinuxCNC G-code
reference). The post refused a dwell on `G73`, `G83` and `G85` by name but
dropped it on `G84` with no diagnostic. `linuxcnc.cps` already writes `P`
on its `G84`.

**What the issue text got wrong.** The issue says that a floating tap
(`CycleKind::FloatingTap`) loses its dwell with no diagnostic. On upstream
main `7ee3c453e` that is not the full picture: `tormach.cps` does not
declare `floatingTapping`, so the engine counts the refusal `floating-holder
tapping is not supported by this post (floatingTapping is not declared)`
(since `3240670c8`), and the in-app gate does not release the program. The
stream that reached `G84` with no `P` and no warning is the rigid `CYCLE TAP`
record with a `P` word (the reproduction of the audit #4653). The drilling
generator writes dwell 0 for a rigid tap, so only a hand-written or older
stream carries it. The fix covers both: the `G84` block now states the
dwell for each tap record that has one.

**An older pin was reversed.** `crates/app/tests/tormach_post.rs` had
`a_tap_posts_g84_with_its_feed_and_no_dwell_word` (from `a535b2dfc`, the
first Tormach post), which asserted "no dwell word, even with a dwell
asked". That pinned the silent drop that this issue reports. The test is
now `a_tap_posts_g84_with_its_feed_and_its_dwell_word` and asserts `P0.5`
for the 0.5 s dwell of its stream. Its feed assert did not change.

**Considered and dropped.**
- Declare `floatingTapping = true` on `tormach.cps`, so that a floating tap
  posts and is released. Dropped: it is a new capability (`feat`), not the
  smallest fix. It also needs a decision for the machines that state
  `rigidTapping: false` (770M, 1100M, PCNC 440): the post refuses each `G84`
  there today, and a floating holder is the case where `G84` could be legal
  on them. That is the maintainer's decision. Until then a floating tap on
  this post stays refused by name, which is a visible refusal and not a
  silent drop.
- Refuse the dwell by name, as for `G73`, `G83` and `G85`. Dropped: those
  formats have no `P` word; `G84` has one, so the post can state the dwell.
- Write `P0` on a tap with no dwell. Dropped: the issue asks for no change
  at dwell 0, and with no `P` PathPilot uses its own dwell (0.5 s for each
  1000 rpm), which `P0` would remove.

**Not verified on a control.** A `G84` with no `P` that follows a `G84`
with a `P` in the same program: the post closes the first group with `G80`
and writes the second `G84` with no `P`, as `linuxcnc.cps` does. If
PathPilot keeps the earlier `P` as a sticky value, the second tap gets the
earlier dwell and not PathPilot's own. No public Tormach page that I read
states this.

**Cost to change later.** Three lines in `onCycle` of `tormach.cps` and the
golden `crates/post/tests/golden/tap_dwell/tormach.nc`.

**Review fix: test file split.** The three tool-change and face-job tests
move to `crates/app/tests/tormach_post/tool_changes.rs`. The parent keeps
the post-format and unit tests. This domain boundary keeps both files
under 400 lines. The child uses the parent helpers. We dropped a helper
copy and a new test binary because neither is needed. The ten test names
and their assertions stay the same. A later move changes module paths only.
