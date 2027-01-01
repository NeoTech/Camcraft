## #10427 - Scope the authored Spot to diameter cone

**What was decided:** Spot to diameter declares only the selected hole axis,
the stated mouth at its entry, and the exact tip from the point angle.
The tip may pass a modeled floor only when explicitly allowed. The default
stays off for new and old projects.

**Why:** The stated cone is intended material removal. The modeled bore is
not a safe proxy for a wider mouth. The separate solid, rapid, stack and
fixture laws must still judge material outside that cone and collisions.

**Considered and dropped:** A global gouge override, an arbitrary Bottom Z,
silently shortening the tip, and a blanket exemption of all modeled walls.
The opt-in is a top-level Drill wire field; it rides the SpotTo cycle in
the domain so ordinary cycles cannot inherit it.

**Cost to change later:** Low for the input and wire; the scoped solid
reader and its negative pins must move together if the cone law changes.

**Reproduction:** On unchanged `b3cf0290f04ab78e96f892af8e4baf148f404c5e`,
`cargo xtask gate test the_6_3_mouth_opt_in_posts_3_150_below_a_3_000_floor --crate camcraft-app --exact`
was red in `test-20270101-014108`: the params door refused the unknown field
`allow_tip_below_hole_floor`. The same pin was green on the issue branch in
`test-20270101-024320`: the default refusal names
`to dia. 6.3 needs 3.150 mm of depth, but the hole has 3.000 mm to its floor`;
the opt-in verifies and posts `Z-3.15`, not a shortened depth. The test also
round-trips the opt-in and proves undo restores it.

**Warning evidence:** The solid fixture `a_spot_cone_keeps_outside_material_and_rapids_separate`
pins two `Gouge` moves (0 and 2) and two separate `RapidInPart` moves (1 and 3).
The UI test `spot_to_two_gouges_and_two_rapids_in_issues` reads those same real
findings and checks both `on 2 moves` lines. Set `CAMCRAFT_10427_SHOTS_OUT` to
capture `10427-issues.png`; the PNG is evidence, not a golden snapshot.
The UI test `spot_to_floor_refusal_and_opt_in_screenshots` also captures
`10427-before.png` (the real default floor refusal) and `10427-after.png`
(the opt-in checked and the same operation generated without warnings).
These three PNGs live under `docs/decisions/10427-drill-spot-to-diameter/`.
