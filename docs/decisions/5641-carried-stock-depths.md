## #5641 - Read proven remaining stock for the 2D depth ladder

**What was decided:** For whole-model 2D Contour and 2D Pocket, read the
regional stock top left by earlier operations when actual stock facets and
a readable, finite prior-stock grid provide that height. Use the lower of
the regional raw-stock maximum and the regional prior-stock maximum. Apply
this reading only to upright operations with analytic declared stock.

Whole-model Contour first reads a conservative cover of all actual stock
facets through the existing stock-cover API, before planning any band. It
then refines the reading over the union of every generated band's reach.
Pocket reads its known cutting region. DXF, open-boundary and picked
Contour forms keep their existing behavior.

Keep the operation's declared Top as the anchor of its depth ladder. Keep
feature-floor passes: a floor may legitimately be closer than one stepdown
to another level. The material-top entry protection and final safety checks
remain in force.

**Why:** The baseline synthetic Face-to-Contour sequence cuts at Z46, Z36,
Z35, Z34, Z22, Z10 and Z0 after facing raw stock from Z47 to Z46. The raw
stock height preserves an air pass at Z46 and adds Z35 alongside the ladder
anchored at Z46. Z36 is the feature floor and remains valid. A proven
remaining-stock height lets the ladder distinguish removed stock from
material that still stands above Top, without moving the requested Top.

The reading stays conservative. Unknown or unreadable prior stock, partial
removal that leaves higher material in the relevant region, and unsupported
tilted frames retain the existing stock reading. Real stock above Top keeps
the first-level and approach protections. This decision does not suppress
the reported Pocket warning; its existing stock reading still determines
whether to show it.

**Considered and dropped:** Replacing the raw stock top globally would let
clearance proved in one region change an operation elsewhere. Suppressing
the warning without a stock proof would conceal material the approach still
has to clear. Removing every pair of levels closer than one stepdown would
also remove necessary feature-floor passes. Changing 3D Pocket generation
is outside this bounded 2D fix.

**Cost to change later:** Extending the reading to more contour forms,
tilted frames or other operation families needs a conservative coverage
proof for their full cutting region and tests for both removed and remaining
stock. No project-file change is required for this derived generation value.

**Catalog decision:** Regenerate the `2d/first-part` NC program and cached
project through `cargo xtask catalog --case 2d/first-part`, after its script's
verification verdict is `ok`. The fixture has raw stock to Z20, Face to Z15,
and Pocket from Top Z15 to Z10. The examined NC difference removes the
175-line Pocket air band at Z15 and its entries and retracts. The Face,
remaining lower planar cuts and Drill output are unchanged.

The first remaining helix also changes: it now starts at Z17 and ends at
Z10, rather than starting at Z15. At radius 1.2 mm its three turns descend
2.333 mm per revolution, below the existing default maximum of twice the
radius (2.4 mm per revolution). Its angle is about 17.20 degrees, below
that default's 17.66 degrees; this fixture sets no explicit angle or pitch.
The five intermediate posted Z coordinates change, while the XY orbit,
feed and final Z10 remain the same. This is an entry change as well as an
air-pass removal.

A blind golden update was dropped. The NC difference must be explained,
the cached project must agree with the generated program, and regeneration
must pass the script's verification before the updated artifacts are
accepted. This decision records the chosen update, not a completed test
result.

The legacy mirror, `examples/first-part.nc`, receives the same assessed
Pocket change through its own documented command:
`camcraft-cli process examples/first-part.camproj -o examples/first-part.nc`.
Keep its v59 project unchanged: this procedure loads and regenerates the
project without saving it. Its four drill cycles retain Z-1; the catalog
example retains its distinct Z-2.803 depths. Copying the catalog NC over
the legacy mirror would change those depths and was dropped. The artifact
search found no further named first-part NC or project mirrors.

**Verification decision:** After this NC-and-documentation-only follow-up,
retry the failed `first_part_programs` step with the gate's `--failed`
mechanism, as documented in the gate skill: "A fix for one red step then
costs one step, not a full run." Also run the pinning tests, catalog suites,
clippy, targeted heavy step and light lane on the new head. A third full
158-step quick run was dropped because the follow-up changes no
implementation or test code and the existing failed-step retry selects the
affected step. The earlier 157 passing quick steps belong to head
`0baf0b4e`; the new-head retry must be reported separately and must not be
described as a full 158-step pass on that head.
