# 3975: Move `catalog_3d_rough_finish::{regenerates, rebuilds}` to the heavy lane

- **Chosen**: Move `catalog_3d_rough_finish::regenerates` and `catalog_3d_rough_finish::rebuilds` in `crates/app/tests/example_catalog/case_3d_rough_finish.rs` to the heavy lane (`#[ignore = "heavy lane (#3975 3d/rough-finish): ... - run with --release -- --ignored"]`), matching `case_2d_slots.rs` (#2861) and `case_multiaxis_wrapped.rs` (#2869).
- **Why**: The two tests take ~29 s idle and up to 60 s under load in debug, hitting the 60 s per-case budget in `support.rs` (`move this case to app heavy: example_catalog`).
- **Dropped**: Raising the debug budget or reducing the `rough-finish` example model, which would either hide debug regressions or alter the catalog fixture.
