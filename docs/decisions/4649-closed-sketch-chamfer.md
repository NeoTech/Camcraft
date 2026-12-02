## #4649 - Closed sketch chains drive 2D Chamfer

**Decision:** A placed DXF profile, or closed chains selected from it, can
drive an upright 2D Chamfer on stock without a part model. Reuse the
existing sketch chain collector and resolved sketch plan, including the
placement and work-offset transforms. Inside and Outside apply to each
selected chain. Auto reads nesting within each profile: an outer loop is
a boss and a hole is a bore.

The entire input is checked before any ride is generated. An open chain
refuses the operation by chain name, including a profile that also contains
closed chains. There is no partial generation of the closed subset.
Each selected singleton is also normalized and required to be nonempty
before Auto grouping. A selected shape that collapses on the grid refuses
by name as too thin to keep on the grid; it must not silently disappear
beside another selected chain.

**Why:** The existing sketch picker owns chain identity, placement and
nesting. The existing closed chamfer generator owns the cone ride, tip
offset, clearance checks and tolerance-bounded XY arc fitting. Reusing
those helpers keeps straight-sided chains linear and uses the same
circular moves that model-edge chamfers verify and post.

Natural Auto chains use the existing whole-region generation when they
belong to one profile, every nesting parent is selected, and their climb
directions agree. Reuse the existing natural-group helper so the
whole-region offset checks can see interactions between neighboring loops.

Explicit sides and selections that cannot group keep their per-chain
meaning. Existing region offset, difference and intersection operations
identify overlapping neighboring offset ride bands and refuse them by
chain name. The existing per-chain offset topology checks still apply.

Before grouping or generating a ride, the selection is checked as
singleton sampled regions, retaining their boundary segments as well as
using intersection, difference and inward-offset operations. The rule
deliberately follows the geometry the planner samples. It is not an exact
relation classifier for the original curves and does not claim to find
every overlap.

Let `e(A)` be the largest chord error of any segment of chain A after
sampling. Lines contribute zero. For a circular segment of radius `R`,
absolute sweep `a` radians and its actual step count `n`, use the stable
formula `e = 2 R sin²(a / (4 n))`. A circle has `a = 2 pi`. Use the real
step count from the existing sampler, including its cap, rather than the
requested sagitta. A rigid translation or turn of the profile or upright
work offset preserves this distance. The implementation adds a floating
arithmetic pad: with `k = 64 * f64::EPSILON` and
`M = max_abs_local_XY_bound + max_abs_pose_XYZ + 1`, each placed chain
uses `b = e * (1+k) + k*M`. The pair allowance is
`E = b(A) + b(B) + grid allowance`. This accounts for coordinate scale;
it is not an exact-conditioning proof at arbitrary floating magnitudes.

The sampler requests `s = (valid_tolerance * 0.05).clamp(1e-4, 5e-4)`.
For each arc or circle it sets `q = min(s/R, 0.5)`, takes an angular step
`h = 2 acos(1-q)` when `q > 1e-12` and `pi/4` otherwise, and computes
`n = clamp(ceil(a / max(h, 1e-4)), minimum_steps, 1024)`.
The minimum is 4 for an arc and 24 for a circle. Consequently the
requested 0.0005 mm sagitta is not a global error bound: at 1,024 steps a
full circle has error `2 R sin²(pi/2048)`, approximately `R * 4.70619e-6`.
That exceeds 0.0005 mm above approximately R106.243, and 0.0001 mm above
approximately R21.249. At tolerance 0.01, R4 has 199 steps and error
0.00049844192937 mm; R200 has 1,024 steps and error
0.00094123808477 mm. The two chain errors add.

The fixed-point region grid has a 0.000001 mm quantum. Rounding one input
point moves it by at most `sqrt(2)/2` grid units. The depth budget is
0.000016 mm: it covers both input roundings, integer intersection
truncation, offset point roundings and cleanup, plus round-join flattening
and tiny endpoint suppression. The identified quantization propagation
is `6 sqrt(2)` grid units; add two grid units of depth for the one-grid
round-join flattening and less than 0.4 grid units for endpoint suppression,
then round the total up to 16 grid units. This grid budget is deliberately
separate from the operation's full tolerance. Before the negligible
ordinary-coordinate arithmetic terms, two
R4 circles at tolerance 0.01 have E 0.00101288385874 mm; two R200 circles
have E 0.00189847616953 mm.

For every pair not skipped by the disjoint-box broad phase, first require
a finite E. Before the empty-Boolean-intersection exit, inspect each
connected ring of the normalized singleton boundary. Refuse if that same
ring has both a strictly outside portion and a portion inside the other
region farther than E from its boundary. Repeat with the roles reversed.
Disconnected rings cannot supply one witness each.

The outside test has no distance allowance. Use checked integer
orientation, even-odd parity and local corner transitions on the existing
Boolean grid, including proper crossings and strict outside vertices.
At a repeated or self-touching vertex, classify departure using boundary
rays from all rings together under even-odd parity, not the largest
individual corner result. The base state counts the rightward ray's
nonincident edges; incident rays between +X and the departing direction
flip that state, while a coincident direction remains on the boundary.
A proper crossing at another boundary corner is left to this corner
classification rather than taking an unconditional outside early exit.
The indexed query must include the nonincident edges needed for parity
as well as every candidate corner on the tested edge. Arithmetic remains
checked; this is not a change to shared winding or region operations.
The deep-inside test subtracts the union of parameter intervals within E
of the other boundary's segments. Classify a remaining positive-length
interval at its reconstructed midpoint only after a local-coordinate
`point_segment_distance` recheck is strictly greater than E. A failed or
ambiguous floating recheck supplies no witness; it is not proof that a
crossing is absent. No new tolerance is applied to the outside test.

This catches an entering boundary even when its outside portion hugs
the other boundary within E and its clipped area disappears on the grid.
Ordinary strict sampled containment has no outside portion. Crossings
without a surviving deep-inside witness can still be accepted. The new
rule adds refusals, leaves E unchanged, and retains the existing pair
refusals below.

For a partial overlap, both singleton differences must be nonempty. Keep
the existing refusal when round erosion of the intersection by `E/2`
remains nonempty. This is the width-related test, subject to grid cleanup.
Also refuse when either
`A intersect erode(B, E)` or `B intersect erode(A, E)` is nonempty. The
directed tests retain the earlier representable-polygon penetration
refusals. They cannot by themselves detect an entering boundary when
Boolean cleanup erases its thin clipped area. The segment-interval test
above addresses that case, adding refusals while retaining all three
existing erosion tests and leaving E unchanged.

Use normalized Boolean `is_empty()` results for the intersection and
both differences, never an absolute-coordinate floating area as an
emptiness test. Such an area can cancel to zero after translation even
when a 50-grid-unit square remains. Determine containment remainder
direction from its exact doubled area on the Boolean's integer grid,
using the same SCALE rounding and checked `i128` products and sum in a
private helper, relative to the first vertex. Conversion uses the same
rounded integer coordinates as the outside test, requires finite values
within 2^51 grid units per coordinate and an exact grid round trip, and
uses checked local `i128` arithmetic. Reject the pair if conversion or
accumulation fails rather than changing the relation at a large placement.
Zero doubled area is neither shell nor hole and also refuses the pair.
Shared `Loop::area` and `is_ccw` are unchanged. Relative floating
shoelace is not used: it can give the wrong sign even for a ring whose
exact doubled area is one grid unit squared.

Use existing `Region::offset_fine` for all three round erosions: its arc
flattening tolerance is one grid unit (0.000001 mm). Ordinary
`Region::offset` is unchanged from the PR base, with its 0.005 mm setting.
The duplicate public `offset_with_arc_tolerance` API is removed. A
sharp/mitered erosion is unsuitable: at re-entrant corners it can remove
more than a Euclidean erosion and hide a deeper overlap. No offset engine
or alternate geometry representation is added.

E is not a promised bound on every analytic intersection found. Replacing
curves by chords can hide a small lens; crossings within E can remain
accepted, and grid cleanup can erase or alter topology before these
checks. The 16-grid-unit numerical budget is not a uniform Clipper-
conditioning theorem or a guarantee for every thin piece. Straight-edge
slivers have no curve allowance; the 0.0001 mm rectangular regression
must still refuse.

Identical distinct chains are refused as duplicate passes. A contained
chain must leave one shell with one hole when subtracted; shared
boundaries are refused, including a strip that splits the outer region
into two shells. Both chains are named. The rule applies to all sides
and tip offsets. Separate, strictly nested and boundary-only touching
sampled regions remain eligible for the existing checks. This does not
promise acceptance of every analytically nested curve or true touch: see
the sampling-phase and grid-alias limits below. The side of an explicit
selection still applies independently to each chain. Existing nonzero
tip-offset ride-band clearance checks are unchanged.

Eligibility to generate does not promise permission to post. A turned
T-junction or two chains sharing a curved edge can generate both rides
and still receive the existing `Crossing` finding on their combined
motion. That finding continues to hold normal posting. Do not weaken the
crossing law or suppress its warning to make a touching-selection control
post. Each control fixes its expected outcome: blocked fixtures require a
Crossing warning and refused post, while clean fixtures require no
blocking warning and a nonempty post. They also require two generated
rides; they cannot accept a new outcome merely because the warning
vector changed. Tangent-circle and known tiny-overlap controls also
require a clean post.

**Known limit:** Two R4 circles centred at X = -3.99995 and +3.99995
overlap analytically by 0.0001 mm. Their 199-point samples can instead
have a 0.000398442 mm gap. This selection generates and posts under the
sampled-region contract, as does the exact tangent control at X = -4
and +4. It is retained as an explicit known-limit pin, not described as
an overlap the check catches. No new analytic geometry engine or blanket
refusal of curved contacts is added.

**Inside curve-sampling limit:** A shape drawn inside another, touching
it or separated by a tiny gap, can already refuse when independently
sampling curves into straight segments makes the outlines cross. This
limit covers every supported curve type, not only circles. It is distinct
from losing a straight-sided gap during grid rounding: the sampled
outlines can cross before quantization. The sampler and planner are not
changed to waive that crossing or use a common partition. Outside-only
touches and unrelated new refusals are not covered by this limit.

At tolerance 0.01 mm, take R4 at `(0,0)` and R2 at
`(1.19994,1.59992)`. The centre vector is exactly `1.9999 * (0.6,0.8)`,
so the drawn radial gap is exactly 0.0001 mm. The current independent
samples have 199 and 141 vertices. With `a=2*pi*21/141` and
`b=2*pi*29.5/199`, inner vertex 21 is past the supporting line of outer
chord 29 by
`1.19994*cos(b) + 1.59992*sin(b) + 2*cos(a-b) - 4*cos(pi/199)`,
approximately 0.000362304385 mm before grid rounding. Inner vertex 91
is about 0.0275642 mm from the outer centre, well inside its approximately
3.99950156 mm polygon inradius. Thus this same sampled ring has an
outside portion and a portion nearly 4 mm inside, beyond the pair
allowance of approximately 0.001011 mm, and refuses the named conflict.
These are derivations for this example, not native execution or a maximum
gap bound. No claim is made that every larger gap is accepted: curve
phase, type and the 1,024-step cap affect actual chord error.

The concentric phase control remains useful: R4 and R3.9999 circles have a
true radial gap of 0.0001 mm. At tolerance 0.01 each samples to 199 sides.
Equal phases give nested polygons. Turning only the inner profile by
`pi/199` radians gives two sampled boundaries that cross: an inner vertex
stands approximately 0.000398442 mm beyond the outer apothem. That phase
is refused as a sampled-region conflict, not described as a detected
overlap of the original circles. This refusal is retained; no new
analytic containment solver or broader acceptance is added.

**Grid-alias touch limit:** Two distinct real triangles can touch along
the base `(0,0)` to `(20,0.000001)` while their third vertices are
`(8,0.00000030)` and `(8,0.00000046)`, on opposite sides of that base.
Both third vertices round to `(8,0)` on the 0.000001 mm grid, producing
coincident sampled-region boundaries. The coincident refusal is retained.
Thus even a real shared straight-edge touch is not universally accepted;
this is a grid-topology limit, not a detected real overlap.

**Inside round-out limit:** A straight-sided outline as drawn can be
entirely inside or on another outline, touching it or separated by a
small positive gap, yet acquire a strictly outside portion after grid
rounding. If that same connected outline also has a deep-inside portion
farther than E, the boundary rule refuses the pair. A gap smaller than
the grid can be lost. Accepting every such rounded pair would also admit
deep thin intersections whose outside portion hugs the boundary. No exact
largest lost gap or universal touch/nesting acceptance is claimed.

For example, use the outer triangle `(0,0), (20,0), (0,34)` and the inner
polygon `(19.520616,0.8149527), (18.520616,2.5149527), (8,6.8), (4,6.8)`.
At the first two vertices the outer wall expression `17x+10y-340` is
exactly -0.000001, a positive perpendicular clearance of approximately
0.000000050702 mm. Convexity proves the edges stay inside as drawn. Both
y coordinates round to the same grid integers, 814953 and 2514953, as
the touching control with y values 0.8149528 and 2.5149528. The normalized
outline is therefore the same: those points lie approximately
0.000000101404 mm outside while `(8,6.8)` lies 6.8 mm inside. This is a
grid-rounding refusal, not a claim that the drawn polygons overlap.

For straight sides, the containment/contact proof uses exact decimal DXF text,
including edges rather than only vertices. Each stored coordinate being
rounded must be the nearest binary64 value to its drawn decimal, with no
placement/import displacement; exact rounding of those decimals to the
grid must give the same normalized outline as the planner. Stored
binary64 numbers need not touch exactly. No fixture is admitted by name.
For curves the proof uses exact stored sampled points and the separate
curve-sampling limit above; it does not require grid rounding to cause
their existing conflict.
Outside-only touches and outlines that stay inside after rounding are
separate cases, not newly covered refusals. The fixed controls distinguish
these cases from loss of a positive drawn gap.

**Existing offset-band limit:** At nonzero tip offset, an overlap or gap
smaller than the grid can round away in the existing ride-band check.
For example, facing walls at X=0 and X=2 with minimum cone radius
1.0000002 mm have an ideal band overlap of 0.0000004 mm. That existing
limit is not changed by the sampled-boundary rule.

**Pair cost:** A bounding-box broad phase quantizes each region-bound
extreme with the Boolean bridge's own `(coordinate * SCALE).round()`
integer quantizer. It skips Boolean work only for a strict gap on that
same grid in either axis. Monotone quantization preserves bounds on all
vertices and segments, so a skipped pair can only have an empty Boolean
intersection. Exact box contact, or a floating gap that rounds to contact,
still receives the complete pair check. The optimization changes no
accepted/refused pair and adds no geometry engine.
Each region that needs a pair check prepares one conservative segment
index, reused by its pairs for capsule, exact-boundary and parity queries.
Inclusive boxes retain contact; distance-query boxes are padded outward
for arithmetic without widening E in the final witness recheck. Distant
segments can be skipped, but crowded or coincident geometry can still
require substantial work. Indexed/brute comparisons check the same pair
results. Boundary-check work includes interval-sort comparisons and the
steps that join intervals, as well as preparation, query, capsule,
arithmetic, parity and boundary-walk work. The nested-circle and crowded
near-boundary controls compare sizes without raising the existing
20-million-work test threshold. This counter is compiled out of production;
it excludes pair enumeration, Clipper Booleans and allocation costs and
does not stop a generated job at that number. In particular,
`closed_chamfer_crowded_near_boundary_counts_sort_and_join_growth` checks
the added Sort and Join accounting at two crowded-boundary sizes.
Earlier totals omitted sort/union work and are not
the expanded counter's totals. Work counts are not elapsed-time
measurements or a general complexity or speed guarantee.

**Touch test contracts:** Each control records import, normalized chains,
planner result, generation and normal post separately. Both pick orders
are covered. The following are fixed outcomes, not a comparison-only
oracle that would tolerate an arbitrary change. The native matrix checks
each stage against its fixed outcome, with the published-code comparison
reported separately from the candidate head's validation.

| Test | Fixed result |
|---|---|
| `inside_and_outside_straight_wall_touches_record_each_stage` | Grid-aligned inside/outside point touches and the outside off-grid slant generate and post. The inside off-grid near-origin slant refuses with both names. |
| `inside_touch_rounded_outside_requires_the_named_deep_conflict` | The drawn-inside-touch triangle that rounds outside refuses `sampled boundaries conflict` with both names. |
| `slanted_shared_edge_round_out_and_stay_in_record_each_stage` | Decimal and dyadic round-out shared edges refuse the named conflict; their stay-in controls generate and post. |
| `internal_circle_axis_and_non_sampled_angle_touches_record_each_stage` | Axis-touch circles generate, but normal post is held by `Crossing`. The nonsampled rational-direction touch refuses with both names. |
| `arc_inside_a_slanted_wall_records_each_stage_at_both_join_tolerances` | The arc/slanted-wall controls generate and post at default join tolerance and 0.00001 mm. |
| `strictly_nested_and_external_separate_controls_generate` | The nested and separate grid controls generate and post. |
| `almost_inside_gap_and_touch_share_the_grid_and_refuse_whole_and_picked` | Touch and positive-gap outlines must normalize to the same grid and refuse the named conflict with no path or post; the stay-inside control must generate and post. Covers all three drawings as whole/picked selections in both orders: 12 inputs. |
| `sampled_curve_positive_drawn_gap_refuses_before_generation` | The reviewed R4/R2 pair with drawn gap 0.0001 mm must show a crossing in the actual imported samples before rounding, then refuse the named conflict with both names and no path/post. |
| `sampled_curve_inside_touch_refuses_before_generation` | R4 at the origin and R2 at `(1.2,1.6)` must show the corresponding pre-grid sampled crossing and named refusal with no path/post. |
| `sampled_curve_clear_nested_gap_generates_and_posts` | Concentric R4/R2 circles have a 2 mm drawn gap; both rides must generate and normal posting must succeed. |
| `sampled_curve_real_crossing_refuses_before_generation` | R4 at the origin and R2 at `(3,0)` really cross; require the named early refusal, both names and no path/post. |

Each curve test covers whole-profile and picked routes in both orders,
four inputs per test. Actual sampled points, normalization, planner,
generation and post are recorded separately; analytic tangency alone
does not supply a sampled-crossing proof.

**Corner coverage:** Each randomized group expected to normalize must
have its own nonzero directed-comparison count. Neither raw diagnostic
inputs nor a different group's successful comparisons can satisfy it.
`each_supported_group_has_a_fixed_accepted_normalization` requires the
one-ring shared-edge and two-ring union controls to normalize and agree
with the unchanged rational oracle. Here accepted means normalization,
not toolpath generation or posting.
`supported_normalization_guard_rejects_either_missing_group` checks that
zero coverage for either supported group fails, while the positive control
succeeds. These checks strengthen tests without changing production.

The inside off-grid slant and nonsampled circle were refused before the
latest outside-witness correction as well; their earlier rules were,
respectively, a shared contained boundary and a sampled conflict. The
decimal-contact proof distinguishes newly added round-out refusals from
those prior limits. Their behavior on published PR head `c274e77e5` must
be reported separately rather than calling them established upstream
limits.

**Boundary compatibility:** Keep the existing 2D Chamfer refusal of
edited Boundary settings. Its cone lies on the picked wall, so the ride
cannot be offset or clipped. The same command door applies to model and
sketch sources before planning; Boundary-based omission or clipping is
not added. Select the intended closed chains instead.

The source door, selection memo and boundary preview use the same sketch
eligibility as generation. No operation fields, serialized project keys
or crate dependencies are added.

**Safety boundary:** A drawn chain carries no permission to cut a kept
part. The initial implementation missed the program simulation credit gate:
a cached sketch chamfer could excuse its bevel over a sharp part added
after generation. The live post recheck already refused that cut by name.
The shared sketch-chamfer predicate now removes its edge-break credit at
the same central gate as stock-source chamfers. Whole profiles, picked
chains and layers, including unresolved typed sketch picks, are judged
against the sharp kept model. Program simulation, render and setup-sheet
simulation use that gate. Existing generation and live post solid checks
are unchanged. This only tightens sketch chamfer simulation; model-edge
chamfers and deburr keep their existing credit and generation paths.

**Cache compatibility:** Add the term
`closed-sketch-chamfer-selection-4649-v2` for sketch Chamfer only,
using the same shared predicate as its other source decisions. Keep
this change to the sketch-Chamfer source digest: it does not itself bump
`GENERATOR_OUTPUT_VERSION` or change model Chamfer, Deburr or another
operation's source digest. The merged upstream baseline already uses
`GENERATOR_OUTPUT_VERSION = 3`; the genuine published-head fixtures were
saved at version 2, so all three reopen stale under the current version.
This global stale result alone does not prove the sketch-specific term.
The published PR head could generate and save an overlapping
sketch path; unchanged inputs alone do not make that old cache valid
under the new selection law. Reopening that real old project must mark
the path stale and refuse normal posting before regeneration; regeneration
must give the named sampled-overlap refusal. The cross-version fixture
is produced by the old build without editing its stamp. An isolated
unit check loads those unchanged fixtures and explicitly uses
`stamp_at(..., 2)`: the model control must equal its saved stamp, while
whole-profile and picked sketch Chamfer must differ from theirs. This
separates this PR's digest change from upstream's version bump.

In the current-version integration check, the old model cache must reopen
stale and refuse posting, then regenerate to Ok and post. Its regenerated
path must match the saved path. The two overlapping sketch fixtures must
reopen stale and refuse posting; regeneration must instead give their
named selection conflict. Neither fixtures nor saved stamps are edited.
These are test requirements; final merged-head execution is reported
separately.

The shared predicate still classifies missing typed chain/layer picks as
sketches, but failed source resolution produces no usable current stamp.
An untyped missing whole-profile entity cannot be classified as a sketch
by lookup; its missing source digest already prevents a current cache.
A renamed resolved profile receives the term and a changed source digest.
For sketch Chamfer only, also hash the precomputed
`SketchData::primitive_signature()` once per drawing used by the source,
for whole-profile and picked-source routes alike. Stable chain IDs remain
unchanged for selection. They deliberately quantize identity and cannot
alone detect a same-name radius replacement that changes the sample
count or pair verdict. The exact primitive signature closes that cache
gap. An edit elsewhere in the same drawing can now stale the operation,
even when its picked chain is unchanged; regenerate it. Other operations'
source digests, including other sketch operations, remain unchanged.
No released build generated sketch Chamfer, so the sketch-only term adds
no released-project invalidation. There is no project schema change;
upstream's existing version-3 cache invalidation is retained.

**Dropped:** Open sketch chains, per-chain side or direction controls,
new motion kernels and drawing-based part-cut allowances are outside
this change.

**Cost to change later:** Open sketch support must establish its material
side and preserve named refusals. Any change to kept-part checks needs
its own safety decision and negative pins. New serialized controls need
the normal project compatibility and stale-cache tests.
