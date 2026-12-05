## plugins-2 - camcraft-plugin-wasm: the WebAssembly host of importer plugins

No issue number yet. This file gets the number of its issue before the PR opens. The PR carries the
`needs-maintainer` hold: it adds an outside runtime (wasmtime) to the workspace, and it changes a process
file (`xtask/src/plan.rs`, below).

**What was decided.** A new crate `camcraft-plugin-wasm` (`crates/plugin-wasm`) runs one approved importer
component of the world `importer-plugin` of `camcraft:plugin@0.1.0` (docs/decisions/plugins-1-types.md).
Its one entry point is `run_importer(package, grant, source, entry, options, control)`. It gives back
`ImportOutput { model, loss_report, log }`: the bytes that the plugin wrote through `model.write`, its
checked loss report and its log lines. It does not touch the CamCraft document. The caller (the `app`
adapter, slice 3) finds the format of the model bytes, checks it against the entry's `formats`, and reads
the bytes through CamCraft's own import path and its gate, as one `ImportModel` undo step.

The order of one run:

1. The grant is checked first (`Grant::effective`): a package whose bytes changed after the approval is
   refused before the component is read.
2. The entry must be an importer entry of the manifest. The options must be one JSON object of at most
   1 MiB.
3. A new engine (fuel, epoch interruption, the stack limit of the grant) compiles the component.
   wasmtime refuses a `max_wasm_stack` over its `async_stack_size` (2 MiB by default) also when async
   support is off, so the engine sets `async_stack_size` to the stack limit plus 4 MiB. No async stack is
   made; the value only lets a grant of more than 2 MiB (up to the importer ceiling of 16 MiB) through.
   A core module or bytes that are not a component are `InvalidInput`.
4. Each import is checked by name before the link. Only the six interfaces of the world are let through
   (types, log, control, clock, source, model). A network interface (`wasi:sockets`, `wasi:http`, a name
   with `fetch`) is `PermissionDenied`; any other import (WASI files, another version, another package)
   is `Unsupported`. A component that does not export `camcraft:plugin/importer@0.1.0` is refused.
5. No WASI is linked. The linker has only the host side of the WIT file.
6. The store gets the fuel, a memory limiter (linear memory over the grant traps), at most 64 instances,
   64 tables of at most 10,000 elements and 4 memories, and an epoch deadline. A worker thread ticks the
   epoch every 10 ms while the guest runs; the callback stops the run at the deadline or at a cancel. The
   run thread has a stack of the grant's `stack_kib` plus 4 MiB for the host.
7. Each host call counts against `host_calls`. Over the count, the run stops.
8. `source`: path "" is the imported file. Another path needs the `input_folder` grant and a plain
   relative path (no `..`, `.`, empty part, hidden name, `/` at the start, `\` or `:`). A chunk is at most
   1 MiB. `FileSource` reads the disk and refuses a symbolic link, also as a folder part; `MemorySource`
   holds the files in memory. `resolve` finds the spelling of the folder when case is ignored.
9. `model.write`: a chunk is at most 1 MiB, the model at most 256 MiB in all. A write over a limit is
   refused to the plugin and also fails the run, when the plugin goes on and returns a result.
10. After the call: a host refusal is the error of the run; a trap is named by its limit (fuel, memory,
    stack, deadline) or is `Trap`; an error of the plugin maps to the host error of the same kind; a result
    is accepted only when a model was written and the loss report passes `LossReport::parse`.
11. `clock.now` gives the milliseconds since the run started, not the date.

**The outside dependency.** `wasmtime = "=48.0.8"` (Bytecode Alliance; Apache-2.0 WITH LLVM-exception),
hard-pinned, `default-features = false`, with only the features `component-model`, `cranelift`, `runtime`
and `std`. Rejected features: `cache` (it brings `zstd-sys`, a C library), `parallel-compilation`,
`winch`, `call-hook`, `async`, WASI. The test fixtures use `wat = "1"` (Bytecode Alliance wasm-tools,
Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT, pure Rust) as a dev-dependency: the components are
compiled from a hand-written `.wat` text at test time, and no `.wasm` file is kept in the repository.

- **Licence.** Apache-2.0 WITH LLVM-exception: compatible with CamCraft's Apache-2.0. The notice, the
  LLVM exception text and the notices of the crates that wasmtime brings in (MIT OR Apache-2.0, MIT,
  BSD-2-Clause OR MIT OR Apache-2.0, and BSD-3-Clause data in `encoding_rs`) are in the new section
  "WebAssembly plugin host" of `assets/ui/LICENSES.md`.
- **One small C file.** wasmtime's `runtime` feature has a build script that compiles one C file,
  `src/runtime/vm/helpers.c`, with the `cc` crate on Linux and macOS (on Windows it is not built). No
  feature turns it off in 48.0.8. It was accepted (decision of 2026-11-30), and it is stated here openly:
  the workspace already builds C for flecs, ring and wayland, so the build machines have a C compiler. No
  other crate of the new tree builds C with this feature set (`wasmtime-internal-fiber` builds C only on
  Windows, and it is not in the tree of these features).
- **Lock changes.** About 65 new crates. One existing crate moves one patch version: `anyhow` 1.0.102 to
  1.0.105, because `wasmtime-internal-component-macro` 48.0.8 needs it. No other crate of the tree changes.
- **Rust version.** wasmtime 48.0.8 needs Rust 1.95. The egui crates of the workspace already need 1.95,
  so the toolchain does not change.
- **Binary size.** Measured in a scratch workspace with a release binary that runs one importer: 0.49 MB
  without the host and 14.1 MB with it, stripped (+13.6 MB). Nothing links the crate yet; the desktop
  binary grows by about this when slice 3 links it.
- **Native only.** The browser build has no JIT. On `wasm32` each dependency of the crate is left out and
  its body is empty (`#[cfg(not(target_arch = "wasm32"))]`): `cargo check -p camcraft-plugin-wasm --target
  wasm32-unknown-unknown` builds nothing of wasmtime. The browser build (`web/build-app-wasm.sh`) builds
  `camcraft-app`, which does not depend on the crate.

**New edge between our crates.** `camcraft-plugin-wasm -> camcraft-plugin` (AGENTS.md "No new dependency
between our crates without a decision"). Imported items: `Package`, `Grant`, `Effective`, `EntryKind`,
`Limits`, `Limit`, `PluginError`, `LossReport`, `MAX_CHUNK_BYTES`, `MAX_JSON_BYTES`, `MAX_MODEL_BYTES`,
`IMPORTER_IMPORTS`, `IMPORTER_EXPORT`, and the WIT file (`crates/plugin/wit`, read by `bindgen!` at build
time). The caller cannot pass these in: the host must check the approval, the limits and the loss report
with the same types that wrote them, and the bindings must come from the one WIT file. A change of
`camcraft-plugin` rebuilds `camcraft-plugin-wasm`. `camcraft-app` depends on both
(`docs/decisions/plugins-3-app.md`), so a change of either also rebuilds `app` and `ui`.

**Process file change (flagged).** `xtask/src/plan.rs`: `plugin` and `plugin-wasm` join `ALL_CRATES`,
`BATCH_CRATES` and `CLIPPY`, so that `cargo xtask gate quick` and `batch` run their tests and clippy
covers them. `the_gate_lists_name_every_workspace_crate` (#4055) failed on this branch without that,
because `crates/plugin` was a workspace member that no list named. Two xtask tests follow the lists: the
fresh-workspace fixture of `step_tests.rs` writes the two crate folders, and `heavy_plan_tests.rs` says
that the kernel does not reach the two crates.

**Considered and dropped.**

- `wasmi` (a pure-Rust interpreter, small, no C): dropped. It has no component model in the version that
  was looked at, so the WIT contract would be a hand-made ABI over core modules, and the plugin authors
  could not use the standard WIT tools. It can come back if the binary size is refused.
- WASI with no preopened folders: dropped. It links far more host code than the plugin needs, and it is
  easy to give too much by mistake. The host links only the six interfaces of the WIT file.
- A new engine for each run, with no compile cache: kept for now. A cached compile is a later change; the
  `cache` feature needs a C library and was refused above.
- The format of the model bytes found in this crate: left to the app adapter (slice 3), which owns the
  import path that reads them.

**Tests.** 33 tests in `crates/plugin-wasm/tests/runtime/` (one directory suite), on hand-written
components: a good importer (model, loss report, log, progress, file name), the clock, errors of the plugin
(unsupported, invalid-input with its field, cancelled), a trap, fuel, the deadline, a cancel, memory (the
default and a narrower grant), the host-call count, the stack (the granted size, the default and a 16 MiB
grant), the
options, the model chunk and the model size, no model, the loss report (not valid, over 1 MiB, too many
items), a stale approval, network and other imports, a core module, no export, an unknown entry, the
`source` paths and the `input_folder` grant, and `FileSource` on disk with links. Each safety check was
broken one at a time in the code, and its test went red; then the code was put back.

**Provenance.** The run order, the limits, the no-WASI and no-network rules and the `source` path rules
have the shape of SolidCraft's published plugin runtime (tangency-labs, MIT OR Apache-2.0:
`docs/plugin-runtime.md`, `docs/plugins.md`, at a5f6bd36f5). No code was copied; each file is written
fresh against the wasmtime embedding API (docs.rs/wasmtime, docs.wasmtime.dev) and the component model
(github.com/WebAssembly/component-model, Explainer.md and CanonicalABI.md).

**Cost to change later.** The host serves `camcraft:plugin@0.1.0` only. A new minor version of the WIT gets
its own bindings beside these. A new wasmtime version is a new pin and a new review of its features and its
C build.
