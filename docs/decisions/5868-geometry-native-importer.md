# 5868: Native solid importer cost on focused geometry builds

## Measurements (Windows, `-j 4`, `CAMCRAFT_NO_SCCACHE=1`)
- Command: `cargo test -j 4 -p camcraft-geometry --lib` (146 passed, 0 failed)
- Cold build (including `camcraft-kernel` and `solidcore*` crates): **296.20 s**
- Warm incremental build: **2.87 s**

## Decision
**Keep** the current `camcraft-kernel` / `solidcore` dependency in `camcraft-geometry` for now.

## Rationale
- Warm incremental test iterations on `camcraft-geometry` take only **2.87 s**, so day-to-day planar/CL/G-code iteration is already fast once the workspace target cache is populated.
- Extracting the native solid importer into a separate adapter crate would require migrating `import::step` callers in `camcraft-app` and `camcraft-sim`, which is not justified while incremental builds are under 3 s.
