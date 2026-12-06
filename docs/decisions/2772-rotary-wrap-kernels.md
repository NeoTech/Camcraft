# #2772 - Rotary wrap kernels: the scoped axis judge and the lobe-valley seed

Branch `issue/2772-rotary-wrap-kernels`. Follows the implementation outline
posted on the issue (the comment of 2026-12-01, the maintainer's answers on
it: the additive-enum law with no version rung, one shared scoped judge,
the conflict detector on the robust fit, and the lobe-valley seed from the
unwired `RadialDrop`). Phases 1 and 2 of the outline are delivered here;
phases 3-5 (the heavy-lane integration proof, the Rotary Parallel/Offset
ladder rewiring, and the chrome) are still open slices of the issue.

## Phase 1 - the scoped stated-axis judge

**Chosen:** the conflict detector, exactly as the outline's §3 spells it.
`axis_stated::judged_any_scoped` / `holds_any_scoped` run the robust fit
(`axis::fit_report`, exposed as `axis::report_of` over claims already
read) and:

- a trusted fit whose axis is the SAME line as a stated line, at the
  fit's own budgets (the directions within `REL_TOL` of angle, the lines
  apart within `REL_TOL` of the part's mean radius about the fitted
  axis) - the stated line is accepted in its canonical form;
- a trusted fit on a DIFFERENT line - refused with the align-the-part
  words naming the part's own fitted axis (`refused_fit`); a genuinely
  different fitted axis is named, never silently overridden;
- no trusted revolution at all (the fit's refusal, or an untrusted
  refit) - a freeform: the first stated line stands.

**Why this shape.** The whole-model revolution gate
(`judged_any`'s 90 % face agreement) is a revolution DETECTOR, needed by
the ring/raster kinds whose ladders plan contact for a turned surface.
Rotary Flow's contact is the radial ball drop, proved against every facet
by the swept-ball guard (`rotary_flow_guard::prove_path`), so the gate
carries no gouge safety for it - the statement does, and the conflict
detector honours the issue's safety floor ("refuse when the stated axis
and the turned faces disagree"). The miter cylinder (#5273) passes
because the angled end face is a minority the robust fit sets aside: the
fit reads the wall's axis, which IS the stated line. A wide D-flat
refuses the free fit outright (its bearing gap fails the coarseness gate
- `axis_point::skip_budget`), so it rides the freeform path and is
accepted with the guard keeping it honest; a narrow D-flat is a feature
the plain fit reads round.

**Dropped:** the outline's [uncertain] "minority turned-face
corroboration" (a scoped fit on the shaft ends with a lower kept-share
floor). The conflict detector already accepts the rotor through the
freeform path, so the refinement adds a gate without changing a verdict;
if a maintainer wants the ends to corroborate explicitly, it is one extra
function in `axis_stated`.

**Dropped:** routing `radial_context_about` (the display read) through
the scoped law. It takes no kind, and only the kinds with radial HEIGHT
FIELDS reach it - Rotary Flow states none (`radial_fields` answers None
for it), so its axis reaches the heights only through the generator and
the verify resolver. `radial_context` (the params-carrying entry) routes
Rotary Flow through the scoped law anyway, naming the seam, so the day
the kind gains a radial field the reads agree by construction.

**Wired in three consumers:** the generator (`generate.rs`, the Rotary
Flow arm only - Rotary Contour/Parallel/Offset keep `judged_any`), the
verify resolver (`rotary_stated::resolve_axis`, which `fixture::
rotary_axis_of` and the draft's axis pick read), and the radial heights
(`radial_heights::radial_context`). No param, no version step-up: the
scoped law turns previously-refused parts into accepted ones and changes
no accepted path.

**Safety, stated plainly:** the tolerance relaxes only the axis gate.
The swept-ball guard stays the backstop - it proves every emitted move
against every facet (`seg_clearance` over all facets, the
interpolated-axis drift bound), and the heights' own radial law still
judges the posed shank. A wrong stated axis on a freeform cannot produce
a silent gouge: the kernel refuses at its own stations, by name.

## Phase 2 - the lobe-valley seed

**Chosen:** seed each station's push-out with the radial drop's own
touch. `rotary_flow` builds one `RadialDrop` over the mesh, axis and
ball; `flow_pass`, `flow_ramp` and `seam_link` read
`centre_radius(v, th)` at each station's own cylindrical place and hand
it to `ball_center` as `contact`. The seed stays the chains' carried
radius EXCEPT where `contact + margin < rho`: a lobe valley the blend
chords over, where the carried ball would rest a whole gap above the
true surface and leave rest material. There the seed descends to the
touch and the push-out rises to the boundary from it. `None` (the ray
meets nothing within the ball radius - air, or past the part's end)
keeps the carried seed, and so does every touch at or above the carried
radius.

**Why the carried radius is not enough.** The blend lerps the two
chains' radii at matched places; the blended azimuth is the lerp of the
two chains' azimuths. On any non-revolution surface the chord of the
profile does not follow the profile, and where the profile is concave
the chord rides ABOVE it: the ball floats, the envelope scan honestly
convicts, and the finish leaves the valley. The drop's touch is the
exact face/edge/vertex contact at that station's own (v, th) - shipped
in PR #4360, unwired until now.

**Why the revolve goldens hold.** On a revolution the blend's carried
radius is the surface radius the chains were picked on, and the drop's
touch stands the ball radius above it - `contact + margin < rho` is
false, the seed stays the carried radius, and the push-out takes the
identical path bit for bit. The pinned digests (the box Lift program,
the integration suites) pass unchanged, which is the regression pin.

**The swept-ball guard is unchanged.** The seeded station is pushed out
by the same march and bisection to the same `r + margin` boundary, and
`prove_path` proves every emitted move after.

## Pins

- Motion unit (`axis_stated_tests`): the miter cylinder and the narrow
  D-flat accepted on the stated line through the trusted path; the wide
  D-flat and the screw rotor and a lobed tube accepted through the
  freeform path; a trusted revolution on another line refused with the
  align words, a hair off refused at the whole-model judge's own
  budget, and the verdict moving with the part.
- Motion integration (`tests/rotary_flow/lobes.rs`): the groove whose
  chains ride its RIMS (rho varies with theta and s - the rotor's
  valley), the oval strip whose two guide arcs chord the profile (rho
  varies with theta), and the D-flat band crossing the flat - each a
  Lift and a Spiral band about the stated axis, every cut station's
  ball gouge-free AND resting on the part within the chord allowance
  (`touches`), the swept-ball proof included.
- App (`rotary_flow_band.rs`): the miter cylinder generating both ways
  the axis can be stated (#5273), the screw rotor generating on the
  stated A with the verify frame reading the same stated line, the
  conflict refusal end to end on a revolve about another line.
- The non-revolution refusal for the ring/raster kinds stands in
  `rotary_stated_axis.rs` (`the_screw_rotor_on_a_stated_line_is_refused_
  by_name`, Rotary Parallel) and is untouched.

## Not exercised

- The reporter's own 1.15 M-facet STEP (a heavy-lane slice, the
  outline's step 3).
- Rotary Parallel / Offset rewiring to the radial drop (step 4).
- Posting the new programs through the Doosan/Fanuc posts (the radial
  field law's crease finding on the existing bar band is prior-reported
  and unrelated).
- A mutation pin at the test level: the valley pins convict the carried
  radius' float by construction (reverting the seed's descent leaves
  the groove's floor a ball radius short and the oval's stations off
  the surface past the allowance).

Provenance: cylindrical unwrapping, iso-parametric flow lines, the
radial drop-cutter and 4-axis wrap practice from published CAM
literature; the scoped agreement reuses this codebase's own robust axis
fit. No vendor material consulted.
