## #5907 - The scallop stepover stays the small-cusp form, documented with its cusp error

**What was decided.** `scallop_stepover` keeps the small-cusp form
`s = √(8·r·tol)`. The formula does not change: this is a doc and test
change only, and it moves no posted program and no golden. The doc
comment no longer says the formula "holds the cusp at `tol`". It now
says the formula is the small-cusp form, that the exact cusp
`h = r − √(r² − s²/4)` runs above `tol`, and the error at three
ratios. The pinning test
`scallop_stepover_small_cusp_form_leaves_a_cusp_above_tol` compares the
return value with the exact law at `tol/r` = 0.01, 0.1 and 0.25.

**Why.** The exact cusp a ball of radius `r` leaves at stepover `s` on
a flat floor is `h = r − √(r² − s²/4)`. The small-cusp form solves the
approximation `h ≈ s²/(8r)` for `s`, so it meets `tol` only inside that
approximation. The approximation understates the true cusp, so the
cusp runs above `tol`: 1.005x at `tol/r = 0.01`, 1.056x at `0.1`, 1.17x
at `0.25`, and toward 2x at the `tol = r/2` ceiling that
`scallop_ceiling` refuses. The error leaves a little more material, not
less, so it is not a gouge; but the surface does not meet the stated
tolerance. The "Done means" of issue #5907 accepts documenting the
approximation with its error, and this issue is effort:low.

**What was considered and dropped.** The exact stepover for a cusp of
`tol` is `s = 2·√(tol·(2r − tol))`, valid for `tol < r`; it leaves a
cusp of exactly `tol`. Switching `scallop_stepover` to that law was
dropped here. It changes the posted program of every 3D finishing
operation: the seven strategies that read it (raster, polar, flow,
shadow, ladder, geodesic, rotary_flow) all feed the value into a pass
spacing, and the change regenerates the 3D finishing goldens. That is a
safety-floor change of effort:max. A prior attempt (branch
`issue/5907-scallop-exact-stepover`, released) found it also moves the
`first-continuous-4axis-part` example past its one-turn bound. That
work is reusable and stays a follow-up. The crossed-raster decision (no
sqrt(2) stepover discount) is not touched: it reasons about relative
spacing, not the absolute cusp height, so the small error above does not
change its conclusion.

**What it would cost to change later.** Switching to the exact law is
one line in `scallop_stepover`, plus regenerating the 3D finishing
goldens and the catalog examples, plus the maintainer's word (posted
programs change). The pinning test
`scallop_stepover_small_cusp_form_leaves_a_cusp_above_tol` reddens on
that switch and moves with it.