## #4634 - Path kernel: the motion-level old-against-new move comparison

**What was decided.**
- A new motion test module, `crates/motion/tests/kernel_laws/move_compare.rs`,
  reads the rings of a toolpath back as pathkernel curves. A ring is a run
  of level feeds that comes back to its start (at least three moves). Its
  exact circle is a ring of arc moves about one centre. Arc moves give
  inner points at each 10 degrees or less.
- The form of two rings (the closed flag and the exact circle) comes from
  `form_gap` in `crates/pathkernel/tests/laws/kit_geo.rs`. `form_gap` is
  split out of the `cut_gap` of PR #4633, and `cut_gap` calls it. The
  motion test binary includes the file with `#[path]`. It is shared, not
  copied.
- Each old ring is matched to its nearest unused kernel piece at its depth
  (a ring, or an open piece when the closing move is lost). The pair then
  breaks on: a form that differs, another direction (the sign of the
  area), arcs cut as chords, or a place gap over 0.01 mm (Hausdorff at the
  vertices). A kernel ring with no old partner also breaks.
- The kernel matches the old planner only for the square pocket with
  Waterline (Inside, Outside, Auto). That is a holding test. All other
  cases are one known-fail test, pinned on the defect #4648.
- Descent travel: the motion entry measure (`common/law_measure/entries.rs`)
  reads the kind of the one move that meets material, not of the whole
  descent. So the #4558 defect (a descent that moves in the air and then
  plunges reads as a ramp) does not exist at the motion level. No change.

**Why.** The readings tables count lifts, entries and engagement. A ring
that loses its closing move, or an arc cut as chords, does not change them.
The pathkernel L7 sees these only against its own record files, and that
crate cannot read the old planner.

**Considered and dropped.**
- The point-by-point `cut_gap` for old against new: the two planners put
  other points on the same ring (arc fits against chords, other starts),
  so it breaks on each ring and reads nothing.
- Reading the kernel cuts from `Emitted::cut_moves`: `pocket_on_kernel`
  returns a toolpath only, and the old planner has no such ranges. One
  reader for the two sides is fairer.
- Moving `kit_geo.rs` into a new shared test crate: a new crate edge for
  one file of test code.

**Cost to change later.** Test code only. A decision that allows a
difference (for example the kernel's own ring set) changes `breaches` and
the case filter `holds`.
