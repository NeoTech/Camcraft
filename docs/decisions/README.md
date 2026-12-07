# docs/decisions - one file per PR, gathered into RECOMMENDED.md at the cut

Issue branches never edit `RECOMMENDED.md`. Every branch appending to the
end of one shared file made each merge re-conflict every other open PR
(user, 2026-11-08: "this is getting annoying"). Instead, a PR records its
decisions in its own file here:

    docs/decisions/<issue>-<slug>.md      e.g. docs/decisions/208-axis-point.md

Use the same entry format as `RECOMMENDED.md`: a `## #N - <title>` heading,
then **what was decided**, **why**, what was considered and dropped, and
what it would cost to change later. One PR, one file. A review fix on the
same PR edits that PR's file, never another PR's.

At a minor or major cut, `cargo xtask decisions --version X.Y.Z` (or its
wrappers `scripts/collect-decisions.ps1` / `.sh`) appends every file here, in issue-number
order, to `RECOMMENDED.md` under a `## vX.Y.Z` heading, then deletes those
files. This file, `README.md`, stays.

## Decision index

| Issue | Decision | File |
|---|---|---|
| #4498 | The menu bar is the revD set (File, Edit, View, Operations, Window, Help) from the command table | [4498-menu-bar.md](4498-menu-bar.md) |
| #5425 | The view cube in the kit look; face labels printed on their faces as a mapped glyph mesh | [5425-view-cube.md](5425-view-cube.md) |
| #5468 | Path kernel rule states the two missing points of decision D2 | [5468-path-kernel-d2-points.md](5468-path-kernel-d2-points.md) |
| #1690 | The gate builds without sccache when its server does not answer | [1690-sccache-fallback.md](1690-sccache-fallback.md) |
| #4500 | The sim replay turns the tilt chain's joint angles (r2, on main's canonical letters) | [4500-sim-joint-angles-r2.md](4500-sim-joint-angles-r2.md) |
| #3803 | The live-ai lane: ignored provider smoke tests that skip without a key or a server | [3803-live-ai-smoke.md](3803-live-ai-smoke.md) |
| #4095 | Klartext post: helix as CC + CP IPA IZ DR | [4095-klartext-helix.md](4095-klartext-helix.md) |
| #4095 | Klartext post: every iTNC 530 release from 340422, flags decide the words | [4095-itnc530-releases.md](4095-itnc530-releases.md) |
| #4095 | Klartext post: the TNC 640 on a manual change machine; cycle names, M137 and cycle 9 as flags | [4095-tnc640.md](4095-tnc640.md) |
| #5184 | 3D Pocket keeps to its picked faces; a pick that cannot limit it is refused | [5184-pocket3d-picked-faces.md](5184-pocket3d-picked-faces.md) |
| #5137 | Haas left-hand tap as G74 under M4; `PARAM TapHand` and the `leftHandTapping` flag | [5137-haas-g74.md](5137-haas-g74.md) |
| #5366 | The tap editor says Left-hand tap; the hint names the leftHandTapping refusal | [5366-tap-hand-label.md](5366-tap-hand-label.md) |
| #4627 | Separate chord tolerance from cusp height | [4627-chord-tolerance.md](4627-chord-tolerance.md) |
| #4095 | DIN/ISO post: helix as pole + G12/G13 G91 H Z, then G01 G90 | [4095-din-iso-helix.md](4095-din-iso-helix.md) |
| #4081 | Grbl 1.1 laser-mode post, laser machine template and machine-mode row | [4081-grbl-laser-post.md](4081-grbl-laser-post.md) |
| #1449 | The setup sheet names the holes of a pre-drilled entry, read from the cached paths | [1449-predrilled-setup-sheet.md](1449-predrilled-setup-sheet.md) |
| #5228 | Workspace layout seam; panes draw as cards over the view ground | [5228-floating-frame.md](5228-floating-frame.md) |
| #5354 | The 3D view renders under the workspace cards through an off-axis lens | [5354-viewport-under-cards.md](5354-viewport-under-cards.md) |
| #5258 | Heidenhain posts: a verified manual tool change is machine-file data | [5258-manual-change-verified.md](5258-manual-change-verified.md) |
| #5198 | Refuse two part-in-spindle setups on one G43 H register with different stick-outs | [5198-shared-g43-h.md](5198-shared-g43-h.md) |
| #5417 | DIN/ISO post: NC 340 420 writes G62 P01 only with software option 2 | [5417-itnc420-option2.md](5417-itnc420-option2.md) |
| #5441 | A DXF profile in a 3+2 setup lies on the setup's own top plane | [5441-dxf-3plus2-plane.md](5441-dxf-3plus2-plane.md) |
| #4882 | Path-kernel contributor rules on main | [4882-path-kernel-contributor-rules.md](4882-path-kernel-contributor-rules.md) |
| #4081 | Laser Profile on a whole placed DXF profile; picked chains wait for #1870 | [4081-laser-dxf-chain.md](4081-laser-dxf-chain.md) |
