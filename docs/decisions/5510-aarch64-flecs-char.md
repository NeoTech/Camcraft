## #5510 - Use the target C character type in the Flecs module lookup

**What was decided:** prepare a draft pull request that patches the published
MIT-licensed `flecs_ecs` 0.2.2 wrapper locally. The module symbol pointer uses
`core::ffi::c_char` at the FFI boundary. Preserve the package license and keep
the locked registry `flecs_ecs_sys` 0.2.1 and `flecs_ecs_derive` 0.2.0 unchanged.
The package source and precise change are recorded in
`vendor/flecs_ecs/PATCH.md`.

**Why:** the wrapper passed a signed character pointer to a binding whose C
character type is unsigned on Linux aarch64. This prevented the app test
target from compiling and reduced review capacity. A target-correct cast
keeps the existing bytes, terminator and lifetime, and also accepts targets
whose C character type is signed.

**Considered and dropped:** no newer fixed release is published. Upstream
commit `e7464a8f2d681c6463169b46b20313ee4e337898` fixes the same call, but
pinning it also imports an unrelated entity lifecycle refactor and changes
the sys implementation and bindings. Editing the local Cargo registry cache
would not repair clean checkouts. Disabling the module feature does not avoid
it while the selected `flecs_base` feature requires it.

**Approval boundary:** the maintainer session authorized this draft in
[issue comment 7411393017](https://github.com/NeoTech/Camcraft/issues/5510#issuecomment-7411393017).
This is not approval to merge or set `merge-ready`. The vendored dependency
still needs the maintainer's own word. The aarch64 hosts cannot use this
unmerged branch to count a review.

The vendored files break the **400-line files** rule: 54 imported Rust files
exceed 400 lines. The maintainer session authorized publishing the exact
third-party source and one-cast patch in
[issue comment 7412130633](https://github.com/NeoTech/Camcraft/issues/5510#issuecomment-7412130633).
That grants no exemption and changes no process file. The maintainer decides
this scope together with the dependency before any merge.

**Cost to change later:** when a suitable published release is approved,
remove the path patch and vendored wrapper, update the lockfile, and rerun
the module import regression and app compilation on unsigned- and signed-C
character targets. The new test joins the existing operations suite and
needs no workflow trigger or process-file change.
