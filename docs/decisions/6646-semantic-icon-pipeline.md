## #6646 - Generate monochrome and colour icon textures from semantic SVG roles

### What was decided

The semantic icon PR keeps the public `Icon` identifiers and the existing
monochrome fallback. It adds a build-time role resolver, committed generated
PNG assets, and one runtime upload policy.

`cargo xtask icons` now does both jobs:

- It keeps the original SVG lint, raster, and PNG drift check for every
  legacy master that has not migrated.
- It validates the migrated semantic masters, then writes mono, dark, light,
  small, knockout, role-mask, and manifest outputs.
- It writes the shared baked-palette constants into the UI crate. This keeps
  the generator and the runtime subtraction colours in one source of truth.
- `--check` covers every registered SVG master, generated PNG, the manifest,
  and the generated UI palette.

The colour scope contains 30 unique assets. It starts with the approved
Setup and Browser set and completes the issue's 12-icon pilot:

1. Setup chrome: New, Open, Model, Save, Undo, Redo, Setups, Stock, Work
   Offset, Tools, Panels, Theme, Generate, and Post.
2. Browser rows: Model, Fixture, Operations group, and Machine.
3. Status: Never, OK, Stale, and Warning.
4. Pilot operation and tool art: Drill tool, Drill, Pocket, Contour,
   3D Pocket, 3D Finish, Swarf, and Multi-axis Contour.

Save also serves Save As. The Operations group serves model groups. The
remaining 83 `Icon` slots keep their monochrome asset. All 112 SVG masters
remain covered. The `trash` PNG remains a legacy PNG-only exception and is
still in the manifest.

The semantic role mask packs:

- red: machining action and machining accent;
- green: machining-dark accent;
- blue: status ink.

The UI composes these roles into premultiplied pixels once per uploaded
texture. It does not parse or rasterize SVG at runtime.

Colour mode uses the active theme accents. A colour-vision remap selects the
existing CamCraft semantic warning and error inks once, then prepares
different RGB bytes. Monochrome bytes do not change. The cache key includes
the resolved palette, paint mode, size class, base/small variant, and badge
knockout. Hover, selected, hidden, disabled, and focus remain draw-time state.

Status ink now has separate dark and light baked values. Both clear the 3:1
non-text contrast floor. The colour-vision ink also clears that floor on the
built-in dark and light grounds.

The 16 px operation plus 9 px badge overlay uses a generated keep mask. The
mask changes RGB and alpha together, so a knocked-out pixel cannot carry
colour above zero alpha. The badge uses the same mask geometry as the review
proof and the UI.

Two small masters are registered:

- `tree-wcs`: the 16 px review joined the three Work Offset arrowheads. The
  small drawing opens the origin and keeps the three axes distinct.
- `badge-stale`: the 9 px review narrowed the clock cutout. The small
  drawing widens that cutout.

The other named pilot candidates, `op-pocket`, `op-pocket3d`, and
Multi-axis Contour, keep their base drawings. Their native 12 px greyscale proofs remain
distinct from their neighbours, so they did not meet the rule for a new
small concept.

The review output contains:

- mono and colour;
- dark and light surfaces;
- 9, 12, 16, and 24 px;
- grouped neighbours and a greyscale toggle;
- operation plus badge proofs;
- an inventory map;
- a portable PNG contact sheet.

`--review` and the full `--sheet` command now use the migrated set and run in
the process test.

### Why

The first 23-asset slice proved the Setup and Browser boundary but did not
close #6646. The seven missing assets were the rest of the issue's named
12-icon pilot. Keeping `Fixes #6646` is correct only when those assets also
use the semantic path. This record therefore describes the completed
30-asset scope, not a deferred pilot.

The issue's 1.25, 2, and 2.5 unit strokes were a provisional authoring
hierarchy. At the committed 32 px raster and the 12-16 px display sizes,
those weights crowded the 3D faces and hid small geometry. Spatial masters
use 50 percent optical weights: guide 0.625, geometry 1, action/status 1.25.
Flat controls use 75 percent: guide 0.9375, geometry 1.5, action/status 1.875.
The parser pins those values, and the native-size review matrix checks the
result.

The ground-colour separation disc was dropped. A disc depends on the row
ground and can leave an opaque halo on another surface. The transparent keep
mask removes the parent pixels instead. It keeps the row behind the badge
visible and provides the same separation in mono and colour modes.

Pre-rendered colour-vision PNG families were considered and dropped. The
role masks already preserve the anti-aliased semantic contribution. The UI
reuses that prepared contribution at upload time, so a remap does not need a
runtime SVG parser or a larger embedded asset matrix.

The original artwork record names the migrated Setup chrome as CamCraft
artwork. The `trash` PNG and Report banner remain Tabler artwork. The site
copies keep byte parity with the app assets and use the same licence file.

### Broader migration

The semantic engine and the completed pilot do not replace the remaining
artwork migration. Future bounded slices can use the same contract:

1. section tabs and tool kinds;
2. operation families;
3. remaining actions and browser rows;
4. legacy PNG cleanup only after all consumers leave `MonoOnly`.

Each slice must keep the full legacy lint and drift checks until its own
master migrates. A slice must add a small master only after its base master
fails the native 9, 12, or 16 px matrix.

### Verification

- `cargo xtask icons`: writes 211 PNG outputs.
- `cargo xtask icons --check`: 0 breaches across semantic and legacy masters.
- `cargo xtask icons --review <dir>`: writes the HTML review, map, and PNG
  contact sheet.
- `cargo xtask icons --sheet <png>`: renders the full migrated review.
- The 13 focused `xtask` icon tests pass.
- The 22 `camcraft-app` preference tests pass.
- The full `camcraft-ui` library suite passes: 3,113 tests, 20 ignored.
- The full `xtask` suite passes 450 tests. The pre-existing Windows package
  fixture remains red because this machine's `Expand-Archive` overload does
  not match the test.
- The site icon byte and licence parity test passes.
- Strict clippy passes for `xtask`, `camcraft-app`, and `camcraft-ui`.
- The 898-step quick gate runs. Its icon, UI, and colour-literal steps pass.
  Three unrelated steps remain red: the waterjet lead-plan test, the
  guided example catalog, and the Windows package fixture. The site step
  skips because Zola is not on `PATH`.
- The light lane passes the motion and MCP steps. It keeps the existing
  `pocket_pass_start` and `offset_pass_start` readings red; no icon or UI
  test is in either failing step.

### What it would cost to change later

Changing a semantic role, packed role channel, or baked palette requires a
coordinated update to the parser, generated masks, generated UI constants,
runtime arithmetic, and committed PNGs. That cost stays explicit in the
drift check.

Changing one theme accent remains local. Changing a small-variant rule
requires a new native-size proof and an update to the manifest and review
sheet. Migrating the remaining mono-only slots becomes a sequence of artwork
changes without another runtime or cache contract change.
