## #3639 - the STL and OBJ readers move to camcraft-geometry

**What was decided.** The pure STL and OBJ readers are now in
`camcraft_geometry::mesh_read` (`stl`, `obj`), with the caps `MAX_FACETS`
and `MAX_VERTICES` and their own error type, `MeshReadError`. The import
facade of `camcraft-app` keeps `import::stl` and `import::obj` as thin
wrappers. `ImportError` has a `From<MeshReadError>` that maps each variant
one to one, with the same text. The app re-exports the two caps. No crate
edge is new: `camcraft-app` already depends on `camcraft-geometry`.

**Why.** `camcraft-sim` and `camcraft-simview` depend on
`camcraft-geometry` and must not depend on `camcraft-app` (#2574, #2593).
They can now read an STL or OBJ mesh. The app paths and error texts stay,
so no caller and no test of the app changed.

**Choices.**

- *A separate error type.* `ImportError` has the STEP, Solidcraft and
  facade variants, which are not the concern of a mesh reader. The reader
  error has only the five variants that the readers return (`Io`, `Empty`,
  `TooLarge`, `Stl`, `Obj`). Dropped: a move of `ImportError` to geometry.
  That moves facade concerns down and changes a public app type.
- *One module `mesh_read`, not top-level `stl.rs` and `obj.rs`.* The issue
  gives the two top-level files as an example. The caps and the error are
  shared by the two readers, so they need one parent module.
- *The ASCII STL grammar is its own file, `stl_ascii.rs`.* The app file had
  439 lines. A new file must stay under about 400 lines. The split is at
  the seam between the binary layout and the ASCII line machine. The code
  of the two parts is the code of the old file: only the error name and
  the visibility of four items changed.
- *`parse_stream` and `READ_BUF_BYTES` are public in geometry.* The hashed
  import of the app (`import/sourced.rs`) reads an STL through its own
  hashing stream, so it needs the stream entry and the window size.
- *The app wrappers stay as modules, not `pub use`.* A re-export would
  change the error type of `import::stl::parse` for each caller. The
  wrappers keep `Result<Mesh, ImportError>`.
- *Tests.* The new reader tests are unit tests in
  `crates/geometry/src/mesh_read/tests.rs`, so no new test binary. The app
  test `the_facade_wraps_the_geometry_mesh_readers` joins
  `crates/app/tests/import.rs`.

**Not done.** `mesh_outward::turn_outward` and the finite gate stay in the
app facade: the issue names only the readers. A caller in `camcraft-sim`
gets the mesh as the file states it, with the reader's own finite and
degenerate checks. The gate map of `xtask` still names the app files; it
was not changed.

**Cost to change later.** Low. A move of the outward pass to geometry
later is one more module and one more wrapper.
