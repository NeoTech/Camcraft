## #6646 - Semantic icon pipeline

### PR intent

`feat(ui): add semantic colour icon pipeline`

Base `main` at `2b473cab06b8764609653cea78d0c205e93e7f84`.
Branch `issue/6646-semantic-icon-pipeline`.
The PR stays a draft until the final gate and independent review complete.

### What was decided

The #6646 PR carries the infrastructure and one shared runtime policy:

- `cargo xtask icons` parses one 24 by 24 semantic SVG master and renders
  mono, dark, light, semantic role-mask, and optional small PNG assets.
- The parser validates roles, accents, same-file masks, live-area bounds, and
  the accepted optical weights: spatial geometry 1, action/status 1.25, guide
  0.625; flat geometry 1.5, action/status 1.875, guide 0.9375.
- CamCraft embeds the generated PNGs. It does not parse or rasterize SVG at
  runtime.
- Each role-mask PNG packs the machining/action contribution in red and the
  machining-dark contribution in green. The generator computes the
  anti-aliased contribution by differential white/black raster renders.
- At upload, Colour mode applies the active theme `accent_hover` to the
  primary machining/action contribution and `accent` to machining-dark.
  Neutral faces, outlines, guides, tool colours, and status colours stay in
  the prepared base PNG.
- `IconSet` lazily caches the prepared texture by icon, paint mode, theme,
  size class, badge-knockout state, and resolved accent RGB values.
- A theme palette change clears the colour cache and lazily uploads only the
  icons requested by the new theme. Monochrome cache entries do not depend
  on the palette.
- Every CamCraft PNG consumer uses one paint policy. Colour is the default.
  The Settings > Appearance > Icon appearance row can select Monochrome.
- The preference persists in `prefs.json`. It is not a project command and
  is not undoable.
- Missing colour assets keep the monochrome mask fallback. Tooltips,
  accessible names, disabled states, and no-GPU fallbacks keep their
  existing behaviour.
- Badge composition keeps the 9 px badge overlay and transparent separation
  mask.
- The pipeline includes deterministic `--check`, a seven-batch production
  path, and the 112-slot current-main review sheet. The added `Panels` and
  `Theme` masters complete the Setup ribbon's View group.

The full local artwork redraw is held as a stacked follow-up. It belongs to
the remaining #5889 and #661 migration, not to the infrastructure review.
Before the #6646 PR is opened, split the engine and preference changes from the
bulk SVG/PNG redraw, and keep only the approved pilot assets required to prove
the resolver.

### Pull request boundary

The #6646 PR is one infrastructure PR:

- `xtask` semantic role validation, deterministic rendering, role masks, the
  generated manifest, the review matrix, and the drift checks.
- The palette-aware `IconSet`, the shared consumer policy, the global
  Colour/Monochrome preference, and theme plus colour-vision invalidation.
- The 23-asset Setup and Browser pilot:
  New, Open, Model, Save, Setups, Stock, Work Offset, Tools, Undo, Redo,
  Panels, Theme, Model row, Fixture, Operations group, Machine, Post, Contour
  profile, Never, OK, Stale, Warning, and Generate fallback.
- Save As reuses Save. Model groups reuse Operations group. The 13 Setup
  buttons therefore use 12 assets.
- Pinning tests, the 16 px operation plus 9 px badge overlay test, the
  generated-asset manifest, and `docs/decisions/6646-semantic-icon-pipeline.md`.
- No unrelated dependency, G-code, geometry, post, or viewport-control change.

Every icon outside the 23 included masters keeps its existing monochrome PNG
as a supported `MonoOnly` fallback. The resolver and runtime must not require
dark, light, or role-mask files for a `MonoOnly` slot.

The full local redraw is a stacked follow-up for #5889 and #661. It replaces
the remaining 89 slots in bounded family commits:

1. badges, chrome, actions, and browser objects;
2. operation-section tabs and tool kinds;
3. operation families and the four registered small variants.

The follow-up records only artwork migration. It reuses the infrastructure
from #6646 and does not change the icon cache contract.

The combined full-icon worktree is therefore not the #6646 PR. It is the
prototype. Before the first push, the #6646 infrastructure and its 23-asset
Setup/Browser pilot must be isolated on the claimed issue branch. The complete
artwork set remains held on a separate local or stacked branch until the
infrastructure review is clean.

### Why

#6646 defines the semantic resolver, generated asset model, runtime cache,
consumer paint policy, and verification gates. The issue says that the
infrastructure work does not replace the icon redraw work.

Putting 100-plus redesigned masters and 300-plus generated binaries into the
engine PR would obscure the API, cache, theme, and preference review. A
stacked artwork PR gives reviewers a small infrastructure diff and a separate
visual migration diff. It also keeps the existing mono path available while
colour artwork moves family by family.

### Proposed PR commit plan

1. `feat(ui): add semantic icon resolver and generated variants`
   - `xtask` parser, linter, resolver, role-mask generator, manifest-facing
     inventory, deterministic build/check, review sheet, and pipeline tests.
2. `feat(ui): add cached colour icon paint`
   - `IconPaint`, theme-derived role composition, light/dark texture cache,
     small variants, badge mask, colour fallback, and shared consumer wiring.
3. `feat(ui): add icon appearance preference`
   - `IconAppearance`, `prefs.json`, Settings > Appearance row, Apply/Cancel/
     restore behaviour, and persistence tests.
4. `assets(ui): add semantic pilot icon masters`
   - the 23 confirmed Setup and Browser pilot assets, including the Contour
     operation row and Stale badge required by the 16 px plus 9 px proof.
     The full artwork set stays in the stacked migration branch.
5. `test(ui): pin icon pipeline and user preference`
   - if the test-only changes cannot join the code commits cleanly.

### Before the draft PR opens

- Make non-pilot slots explicit `MonoOnly` entries. `cargo xtask icons --check`
  must allow the legacy mono fallback and reject a missing required colour
  output only for migrated slots.
- Add the generated manifest and pin each master, paint mode, variant, size
  class, palette role, and output path.
- Add colour-vision mode to the icon cache key and palette invalidation path.
  Test a change from Off to each remap with prepared pixels and no raster work.
- Keep the real 16 px Contour operation plus 9 px Stale badge composition
  test on both dark and light surfaces, with the transparent separation disc.
- Add explicit tests for selected, hover, disabled, missing-asset, and painted
  fallback behaviour.
- Split `xtask/src/icon_svg.rs`; the new source file is 469 lines and exceeds
  the 400-line rule.
- Rebuild the isolated #6646 branch, run `cargo xtask icons --check`, the
  focused tests, the full UI library suite, the quick gate, the light lane,
  clippy, and launch a fresh executable.
- Re-read the issue claim and exact remote head immediately before the push.
  The expected remote must still be absent.
- Open the PR as a draft. The title is
  `feat(ui): add semantic colour icon pipeline`.

### Draft PR body

The PR body will contain:

- what changed;
- the 23-asset Setup and Browser pilot;
- the role-mask and cache-key design;
- the colour/monochrome and theme/colour-vision behaviour;
- every gate and pinning test with its result;
- what was not exercised: no machining output, geometry, post, or viewport
  control changed; the full artwork migration stays in a stacked PR;
- `Changelog: Add semantic colour icons with theme-aware accents and a Colour/Monochrome preference.`;
- `Effort: high`;
- `Fixes #6646`.

### What was considered and dropped

- One PR containing the engine and every redesigned icon was dropped for
  review scope. The binary asset count hides whether the engine behaviour is
  correct.
- Runtime SVG parsing was dropped. It adds per-frame work and makes `resvg`
  a UI dependency.
- Runtime blue-pixel replacement was dropped. Anti-aliasing and overlapping
  semantic layers make colour replacement depend on hidden SVG paint order.
- Runtime rerasterization for a theme change was dropped. Generated role
  masks retain the needed contribution while the renderer still uploads one
  prepared texture per used icon.
- Recolouring monochrome PNGs at draw time was dropped. It cannot preserve
  stepped face shading or multiple semantic colours.
- A separate cache entry for hover, focus, selected, or disabled state was
  dropped. Those states remain draw-time transforms.
- Reusing the SolidCraft kit's artwork was dropped. CamCraft keeps its own
  original master set.

### Gate plan

- `cargo xtask icons`
- `cargo xtask icons --check`
- `cargo test -p camcraft-app --test view_prefs`
- `cargo test -p xtask --bin xtask icons_tests`
- `cargo test -p camcraft-ui --lib`
- `cargo xtask gate quick`
- `cargo xtask gate light`
- `cargo clippy -p camcraft-app -p camcraft-ui --all-targets -- -D warnings`

The PR body will name the 9 px badge overlay test, the 12/16/24 px review
matrix, the Settings preference test, and the no-runtime-SVG check. A 3D
geometry or post-output suite is not expected because this change does not
alter machining output.

### Verification

- `cargo xtask icons --check`: 0 breaches.
- `camcraft-app` preference suite: 20 passed.
- `camcraft-ui` library suite: 3,016 passed and 19 existing ignored.
- Focused tests pass for:
  - the exact 23 colour slots;
  - `MonoOnly` fallback;
  - theme and colour-vision cache invalidation;
  - Colour/Monochrome persistence;
  - the 16 px Contour plus 9 px Stale badge overlay on light and dark;
  - Panels and Theme ribbon mappings;
  - every workspace ribbon glyph;
  - role-mask reconstruction.
- `cargo clippy -p camcraft-app -p camcraft-ui --all-targets -- -D warnings`
  passes.
- The quick gate ran 894 steps. The icon and UI policy failures were fixed and
  pass on retry. Two untouched xtask policy tests remain red in the single
  aggregate binary:
  `release_tests::windows::package_stages_and_zips_on_windows`, and
  `site_step_tests::each_path_that_a_site_test_names_is_an_input`.
- The light lane passed its build, motion steps, and MCP step. Two untouched
  pocket-reading tests remain red:
  `pocket_pass_start` golden output, and the old 3D Pocket readings.
- The site step skipped because Zola 0.23.6 is not on `PATH`; that skip is not
  a pass.

### Cost to change later

Changing the semantic roles or cache key is cheap while the resolver and
assets stay in one build pipeline. It becomes expensive after independent
consumers assume a hardcoded mode or after generated assets are consumed
outside CamCraft.

Changing the theme palette is local if each role remains stable. Changing a
role name requires updating SVG masters, the resolver, tests, and generated
assets together. Splitting the artwork after the engine merges creates a
small review sequence but requires the mono fallback to remain until each
family lands.
