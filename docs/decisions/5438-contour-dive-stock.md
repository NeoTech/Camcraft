## #5438 - 2D Contour reads setup stock footprint on `ContourParams` for plunge checks

**What was decided.** `ContourParams` gains `pub stock_footprint: Option<Region>`
(and `ContourParams::over_stock(xy)`), backed by `plunge_law::Solid::under`
over the tool disc (`tool_diameter * 0.5`). `OpParams::Contour` in
`generate.rs` populates `stock_footprint` with a conservative cover of the
stock when the tool is not centre-cutting. The cover is the convex hull of
every stock facet vertex in the generator's local XY frame, grown outward
by its mesh error allowance plus a 0.01 mm rounding margin. Without declared
setup stock, no cover is available. The part alone does not prove where the
raw stock ends. When the operation's source is the declared stock itself,
its material facets supply the cover.
For any other operation source, missing stock facets supply no cover.
`geometry::stock_cover::footprint` builds the cover. The Contour caller
supplies the stock-frame conversion; stock-source material is already local.
An invalid input or transformed vertex, a degenerate hull, a geometry error,
an empty cover or an out-of-range cover vertex gives `None`. The plunge
check then treats the stock as unknown solid.

`operation::contour_stock` collects the allowance with the declared stock
into the generation job. `stock_cover::mesh_chord_error` supplies the
parametric mesh bound. A box
has no mesh error. A cylinder uses `r * (1 - cos(PI / CYLINDER_SEGMENTS))`,
the largest gap between the true round and an inscribed mesh chord.
A stock copied from a model uses its known mesh fidelity and recorded chord,
or the importer's chord cap at full fidelity. Unknown fidelity supplies no
cover. A carried enclosing box (#319) keeps the larger of the mesh
allowances of the declared stock and of the incoming setup's stock, because
the box encloses their meshes only; an unknown bound on either side supplies
no cover (dropped: zero allowance for the carried box, which let a dive pass
between a mesh chord and the true round).

In a setup that is entered with carried stock, the cover holds a proven
bound of the incoming stock on every carried path (third review).
`carried_stock::judged` returns `Incoming` (the origin setup and the uncut
origin block, carried through the turns) also on its paths that substitute
nothing. `contour_stock::carried_cover` gives the job the facets that the
cover hulls: the judged stock (the enclosing box, else the mesh of the
declared stock), the simulated incoming block, and the physical incoming
bound described below. The allowance is the larger
mesh error of the declared stock and of the origin stock. An unknown mesh
error on either side, or a declared stock without a mesh, supplies no cover.
The facets ride beside `stock_facets` and turn with them into the frame of a
yawed WCS (`WcsYaw::enter_facets`). They are read by the Contour cover only:
the stock that the other laws judge (#319) is not changed. Missing declared
stock still supplies no cover. Rigid frame changes preserve the error bound;
its XY projection cannot increase the bound.
The fourth review found that a simulated lattice block is not a physical
clearance bound. The simulation accepts a near-quarter rotation by snapping
its coefficients to -1, 0 or 1 (`LatticeTurn::from_matrix`). Far from the
origin, the snap moves a face by more than the cover margin. The Contour
cover therefore also places the origin setup's stock box by the stored
placements (`contour_stock::placed_incoming`): the eight corners go through
the raw `setup_relative::transform_between`, with no snap, and the box of
the results is grown by a proven bound of the numeric error:
- a quaternion of norm^2 `n` turns `p` to `R p + (n - 1)(R p - p)`, at most
  `2|n - 1||p|` from its unit turn, so each quaternion read (both placements
  and their composition) adds `|n - 1|` times 4x the summed magnitudes of
  the corners and the placements;
- rounding adds `1e-12` times the same sum (fewer than 100 rounded steps
  on values below 4x the sum need less than `5e-14`).
At the review's 1e9 mm the pad is 0.003 mm. The placed box joins the
facets of the cover, next to the simulated block; it does not replace it.
A missing setup or stock record, a placement `transform_between` refuses,
or a value that is not finite or reaches the existing 1e12 mm cover limit
gives no cover. The existing `CENTER_CUT_REFUSAL` then blocks the dive.
The shared carried simulation and the other stock laws are unchanged.

A held earlier form of this fix (not pushed) accepted only rotations whose
coefficients are exactly -1, 0 or 1 and gave no cover otherwise. Its
near-lattice pins went red for that reason only: their fixture never put
the incoming face beside the dive (below). It also refused each carried
dive of a setup turned by `quat_from_yaw(pi/2)` (coefficients a few 1e-16
off 0), a legal air dive in the usual quarter-turned setup. The error bound
above keeps those dives and still refuses the review's case.

This cover is used for Contour only. In `machining2d`, `contour_step::graze`
(with `descent_dive::feed_down_over`), `contour_link::guard`, and
`contour_chain::plunge_open_chain` allow a non-centre-cutting dive when
`over_stock` proves the tool disc stays clear of the footprint, and still
refuse with `CENTER_CUT_REFUSAL` when the disc overlaps stock or no
footprint is given (`None` or empty).

**Why.** Without the setup's stock footprint, every wall-side, open-chain, and
keep-down dive treated all material outside the wall as unknown solid and
refused non-centre-cutting tools even when the lead-in started in open air
clear of the stock. Placing `stock_footprint` on `ContourParams` passes the
single stock model through all contour entry points (closed contours, open
chains, avoided, picked, whole-model, and finish bands) and keeps
unaccompanied direct tests fail-closed (`None` -> solid).

A sampled union of Z sections can omit a thin flange between its sample
planes. It cannot prove that a plunge passes through air. The convex cover
includes every facet at every height. Its outward margin accounts for mesh
chord error and region grid rounding. It can refuse a safe plunge into a cavity or beside concave
stock that the hull fills. This conservative refusal is preferable to an
unproved plunge through stock.

The second review found two gaps in the first conservative cover. An
undeclared plate can extend past the part's outline. A round stock mesh also
stands inside the true bar between its vertices. The maintainer required
both gaps to be closed before a new safety review. The earlier part fallback
and fixed rounding margin alone are therefore replaced by the choices above.

The third review found that the carried rule covered the substitution path
only. Where the declared box holds the bounds of the incoming MESH,
`judged` substitutes nothing, and the cover was the declared box alone with
its own allowance of 0. Mesh bounds do not prove where the true stock ends:
a yawed D300 bar has its mesh inside a 299 mm box and its true rim outside
it. The same containment test reads the world bounds of the declared box,
so a yawed declared box "held" an incoming block that stands beside it. The
uncut block with the origin mesh error is a proven bound in both cases, and
it does not depend on which path `judged` takes.

The fourth review used a 297.8 x 20 x 108 mm box at Y1,000,000,000 mm.
A -9e-10 rad Z rotation and a -1,000,000,000 mm Y translation put the
physical face at X149.800, while the lattice face was X148.900. The planner
generated a non-centre-cutting plunge at X149.789 with no warning. The
placed box ends at X149.803 there, so the dive is refused.

The test fixture needs care: `MoveModel` of the only part moves every box
stock by the same move (stock follow, `move_model.rs`). The held fixture
declared the box at Y1e9 and then moved the boss by +1e9 in Y; the box
followed to Y2e9 and stood 1e9 mm from the dive in Setup2. There the dive
is in real air, and the PR head generating it was correct. The fixture now
declares the box so that it follows the boss to Y1e9 and comes back beside
the dive. The held half-turn pin failed for the same reason: the turned
boss dragged Setup1's block to X-309.4..-289.4, the half turn carried it to
X289.4..309.4, and the box that #319 judges (that block joined to the
declared block at X-10..10) holds the dive at X149.79. That refusal is the
existing #319 law and correct for that fixture. The pin now leaves the boss
in place and puts the incoming block where a mapping that ignored the turn
would cover the dive.

**Regression pins.** `without_declared_stock_outside_boss_still_refuses`
checks both plunge and arc entry without declared stock.
`true_cylinder_rim_between_mesh_chords_refuses_non_centre_cutting_dive`
checks the app's refusal near the true rim of a D300 bar.
`cylinder_cover_contains_true_rim_between_mesh_chords_in_rotated_frame`
checks the cover after translation and rotation.
`missing_or_invalid_mesh_allowance_cannot_prove_air_clearance` checks the
conservative result when the allowance is absent or invalid.
`unknown_stock_fidelity_cannot_prove_outside_lead_clearance` checks that
unknown fidelity on a stock copy cannot prove an air plunge.
`declared_stock_as_operation_source_keeps_air_entry` checks the permitted
material fallback when the operation's source is the declared stock.
`carried_rotated_cylinder_keeps_mesh_chord_allowance` and
`carried_incoming_rotated_cylinder_keeps_its_mesh_chord_allowance` check the
refusal in a carried setup, for a yawed D300 bar as the declared stock and as
the incoming stock.
The pins of the third review are in `operations/contour_dive_carried.rs`:
`carried_true_round_past_covering_declared_box_refuses` (the reviewer's
case: yawed D300 bar carried into a 299 mm declared box),
`carried_unknown_incoming_fidelity_inside_declared_box_refuses` (an incoming
stock copy of unknown fidelity inside the declared box),
`carried_block_beside_yawed_declared_box_refuses` (the world bounds of a
yawed declared box hold the incoming block, the box does not),
`carried_block_turns_with_a_yawed_wcs` (the incoming block follows the stock
into the generator frame) and
`carried_box_inside_declared_box_keeps_the_air_dive` (a dive in real air
beside both stocks still generates).

The fourth-review pins are in `operations/contour_dive_carry_precision.rs`:
`near_lattice_carry_must_keep_the_exact_incoming_face_for_dive_proof` and
`opposite_near_lattice_rotation_also_refuses_the_incoming_face` (the
review's case, both signs: refused), and three air dives that must still
generate: `exact_translation_keeps_a_dive_clear_of_the_incoming_face`,
`exact_half_turn_keeps_a_dive_clear_of_the_incoming_block` and
`rounded_quarter_turn_keeps_a_dive_clear_of_the_incoming_block`. Without
the placed box, the two near-lattice pins generate the review's plunge
(X149.789 Y-0.081, 61 moves); with the placement turn ignored, the two
turned air dives are refused.

**Considered and dropped.**
- A sampled footprint, including one with more samples: any fixed sample
  count can miss a thin feature between the planes.
- The part outline when no stock is declared: it cannot bound the raw stock.
- A fixed 0.01 mm margin alone: it cannot cover the chord error of a large
  round stock. Its error grows with the stock radius.
- Guessing an analytic shape from its facets: the declared stock and fidelity
  records already provide the required error bound.
- The exact union of all projected triangles: it can preserve stock cavities,
  but needs more geometry work than the conservative cover for this fix.
- Changing the shared sampled projection for Face and posed operations:
  this review fix changes the Contour caller only.
- Duplicate `_with_stock` wrappers on the public contour functions (similar to
  adaptive roughing's `with_stock`): `ContourParams` already holds entry and
  approach parameters, whereas duplicating the nineteen `contour*` public
  entry points would widen the API for the same one field.
- Checking only `contour_step::graze`: `graze` calls `descent_dive::feed_down`,
  which calls `plunge_law::guard` unconditionally, and `contour_link::guard` /
  `contour_chain::plunge_open_chain` are separate axial-dive doors that must
  follow the same stock clearance rule.

- Growing the bounds inside `judged` by the incoming mesh error and
  substituting the enclosing box when the declared box does not hold them:
  it changes the stock that the rapid, entry and overhang laws of #319
  judge, and the note on each carried round bar. The cover is the only
  reader that needs the bound, so the bound goes to the cover only.
- The carried BODY (what the earlier cuts leave) as the incoming bound: it
  is read from a grid cut out of the mesh. A cut that ends at a mesh chord
  removes the grid columns there and can leave the true stock outside the
  chord, so the body grown by the mesh error is not a proven bound. The
  uncut block is. The cost: a dive into the room that an earlier setup cut
  free, inside the uncut block, is refused for a tool that is not
  centre-cutting.
- Refusing each non-centre-cutting dive in a carried setup: safe, but it
  drops the air entry also where both stocks are proven clear.
- Treating the lattice rotation tolerance as a stock-clearance tolerance:
  its spatial error grows with the distance from the origin.
- Mapping accepted rotations without a proven arithmetic bound: a finite
  result alone does not prove that rounding stays inside the cover margin.
- Accepting only rotations with coefficients of exactly -1, 0 or 1 (the
  held earlier form): safe, but it refuses each carried dive of a setup
  turned by a rounded quaternion such as `quat_from_yaw(pi/2)`.
- Changing the shared carried simulation for this Contour fix: the cover
  can refuse an unproved dive without changing its other consumers.
- Not changed here: the carried overhang note of #319 still reads mesh
  bounds. A feed move (not a dive) that cuts the true round outside a
  declared box that holds its mesh gets no note, as on `main`.

**Cost to change later.** One public field on `ContourParams` and one helper
(`over_stock`) shared by the three plunge-guard doors in `machining2d`.
A tighter conservative stock cover can replace the hull without changing
those doors or the stored operation parameters.
