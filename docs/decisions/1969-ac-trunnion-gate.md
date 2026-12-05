## #1969 - The machine program gate on an AC trunnion with no RTCP

**What was decided.**

- On a machine whose control states `rtcp: false` and whose
  work-turning rotaries nest as one chain (C riding on A), `machine::
  check_ops` judges each simultaneous section that the non-RTCP AC
  trunnion pass posts on the post's own solution of its path (`app::machine::trunnion_stroke`), not on the tool axis's
  canonical `[A, B, 0]` letters. Those letters name a B that this
  machine does not have, so a lean toward X was refused as "states no
  B axis" although the trunnion reaches it with C and A.
- The solution is `ChainMachine::solve` (`camcraft_post::kinematics::
  chain`), the one solve the #1973 track also reads: the section as the
  pass builds and solves it, from the entry `fixture::chain_posting`
  carries in program order.
- Which sections the pass posts is the post's own predicate (review of
  #5219): `rtcp: false`, a simultaneous section, and a script that
  declares `trunnionInverseKinematics = true` (`trunnion_ik::declared`,
  read by `dialect::runs_trunnion_pass`). A simultaneous section whose
  post does not declare it is refused by name: that script gets the
  stream untouched and writes the canonical letters (B 20 on a machine
  with no B). Reading only the first two conditions passed such a
  program clear.
- An indexed (3+2) section keeps the canonical judgment. Its letters are
  the script's: `mach4.cps` solves A and C itself, another script may
  write the canonical ones, and no manifest flag says which. Judging the
  solver's A and C would pass a canonical B the machine lacks.
- A path the solver refuses (an A outside its travel at every turn of C,
  an axis the cradle cannot reach) is refused with the solver's reason
  and the path move it stops at, when the solver names one.
- The pass posts the solved X, Y and Z (the machine's less the work
  datum), so each solved pose is judged against the X, Y and Z travel,
  as the pass's own `within_travel` reads them, with the same wording.
  The tip's travel check is left out for it. The solve takes the
  setup's trunnion mount (#5007, `setup_trunnion::effective`): its
  pivot, part offset and work datum, as the pass reads the stream's
  PARAMs. A mount that does not resolve is refused by name.
- A simultaneous section whose work offset is not at the world origin
  is refused by name (`fixture::off_origin`, from #1973): the pass
  solves the record's world X, Y and Z, so the solve here cannot be
  matched to what it posts. The post was already blocked for it by the
  fixed-steel check; the machine check now says it too, instead of
  passing it clear.
- `MachineCheck::check_path_with` takes `Judged { travel, pose }`: what
  the caller judged on the posted motion. `check_path` keeps its
  signature (`travel` is the lathe stroke's flag, `pose` false), so the
  NC-file check and `camcraft-sim check` are unchanged.
- Every other machine keeps the canonical letters and the tip's travel,
  word for word: a controller-RTCP head (tilthead.mch), a 4th axis,
  3 axes, and two rotaries that do not nest.

**Why.** The gate must judge what is posted. The pass already refuses
an A outside its travel and a solved pose outside the linear travel;
the gate now says the same before the post, by name, and passes what
the pass posts.

**Rotary speeds.** The issue asks for rotary speed ceilings. The pass
fits each simultaneous move's inverse-time feed to the stated axis
speeds (`AxisSpeedLimits`, G93), so the posted motion never asks an
axis for more than it states, and a rapid's rate is the machine's own.
There is nothing for the gate to refuse that the post would post, so
no rotary speed refusal is added. The linear feed ceiling stays as it
was.

**Tests.** `crates/app/tests/machine/ac_trunnion_gate.rs`, over the
invented trunnion of `ac_trunnion_swing`: a lean the trunnion reaches
passes and posts through a script that opts into the pass (the program
carries the solved A and an inverse-time feed); an A outside its travel
is named and blocks the post; a pivot swing past a linear stroke is
named where every tip is inside. The first three fail with the judge
left out (the canonical "states no B axis", and no stroke refusal).
Review of #5219: the same lean with a script that does not declare the
pass is named and blocks the post (the review's probe); a 3+2 section
keeps the canonical "B axis" refusal; a setup work datum 250 mm off the
platter puts the solved X past its travel; a mount that does not
resolve is named. The last three fail without the fix; the probe is
fixed by the shared predicate of #1973's `chain_posting`.

**Not done.** A controller-RTCP AC machine still reads the canonical
letters (out of this issue's scope). No shipped post opts into the pass
yet, so the posting test uses its own script. A 3+2 section posted by a
script that solves A and C itself (`mach4.cps`) is still judged on the
canonical letters: judging it on the solved pose needs a manifest flag
that says the script posts the solver's A and C (or #3591's single
solver). Pattern copies (`posting_pattern`) still call `check_path`
with the canonical letters, the stricter side. `slides` repeats
`trunnion_ik::within_travel`'s test; a shared function is a follow-up.
