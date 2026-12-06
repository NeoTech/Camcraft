## #5660 - Match the operation guides to current behavior

**Decided:** Correct the confirmed behavior, default and UI-name mismatches
in the operation guides. Audit against main at
`b33e23ef7de51a8a2beed98ebc029f61c20bc9fd`. List all nine pages checked:

| Page in `site/content/guide/operations/` | Finding |
|---|---|
| `_index.md` | Add missing operation kinds; correct batch generation progress. |
| `operations-2d.md` | Link the existing Probe page; correct Pocket strategy choices and optimal-load use. |
| `operations-3d.md` | Correct the tool-sized Pocket entry default; document Chord tolerance. |
| `operations-turning.md` | Correct Facing heights; distinguish the partial part-in-spindle setup mode from a complete workflow. |
| `operations-probing.md` | Remove unsupported posts from the probing support list. |
| `operations-plasma.md` | Include Center Punch in the introduction. |
| `operations-edm.md` | State the supported side-feed posting limits and typed start/exit rows. |
| `operations-laser.md` | Sampled defaults and UI names agree; no confirmed correction. |
| `operations-waterjet.md` | Sampled defaults and UI names agree; no confirmed correction. |

**Why:** The current registry, parameter seeds, UI rows and post hooks
contradict these statements. The source audit checks selected behavior and
changed features on every page. It does not prove every sentence of the
long 2D reference or every numerical EDM example. No real control was used.
The missing-feature coverage task tracks automatic tab suppression and the
remaining part-in-spindle guide work separately.

**Considered and dropped:** Do not present part-in-spindle mode as a complete
UI and posting workflow. Do not remove the historical Offset warning or its
issue links in this patch; the separate reference audit covers them. Do not
rewrite numerical examples without fresh evidence. Do not add software
behavior tests for a documentation-only correction.

**Cost to change later:** Edit the relevant guide when the corresponding
UI, generator or post changes. The guide does not change runtime behavior,
project files, dependencies or NC output.
