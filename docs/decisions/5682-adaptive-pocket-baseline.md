## #5682 - The catalog case 2d/adaptive-pocket gets the open-edge program of #5185

**What was decided.** The committed `adaptive-pocket.nc` and
`adaptive-pocket.camproj` are built again from `build.camscript`
(`cargo xtask catalog --case 2d/adaptive-pocket`). No source file changes.

**Why.** Merge #5296 (the open-edge law of #5185) moved the Pocket finish:
the tool centre now passes the open edge at X30 by half a radius. The merge
did not rebuild this case, thus its two heavy tests failed.

**Checked before the change.** A script of our own, not CamCraft's verifier,
swept the flat D6 cylinder along each move of the old and of the new program
(a sample at most each 0.05 mm) against the box model of
`model/gen_adaptive_pocket_obj.py`.

| Check | Old | New |
|---|---|---|
| Wall or floor penetration beyond 0.0015 mm | none | none |
| Rapid into remaining stock (0.2 mm cell grid, 0.15 mm margin) | none | none |
| Largest axial depth that one feed move takes | 3.0 mm | 3.0 mm |
| Floor cells that a D6 tool can reach and that stay above Z6 | 70 | 0 |
| Cells where the new program leaves more stock than the old one | - | 0 |

In the project file only the version number (85 to 88) and the cached moves
of Pocket finish differ. The Adaptive rough section does not change.

**Limit.** The case has no fixture and no vise. The tool centre goes to
X31.5, beyond the part. In a real setup the open side must be free; the
collision checks of the post judge a fixture that the setup states.

**Considered and dropped.** To change the motion back: it is the intended
law of #5185. To add the check script to the repository: it knows this one
box model only.

**Cost to change later.** Build the case again with the same command.
