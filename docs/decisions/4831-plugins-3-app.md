## #4831 - the app side of importer plugins: install, approval, import, CLI and MCP

**What was decided.** `camcraft-app` installs, approves, lists and removes WebAssembly importer plugins,
and imports a model with an approved plugin into the document. The app's code is in
`crates/app/src/plugin/` (`manage`, `import`): the CLI and MCP adapter, and the import into the
document. The disk work that touches no document is in `camcraft-plugin` (`folder`: the read and the
install copy of a package folder; `grants`: the approval files; `review`: the install review), which
builds for every target; the grant file is saved with the app's `machine::store::write_atomic`, passed
in. The CLI lane `camcraft-cli plugin`
(`crates/app/src/cli_plugin.rs`) and the MCP tools (`crates/app/src/mcp/plugin_tools.rs`) call the same
functions. The package types are in `camcraft-plugin` (docs/decisions/4831-plugins-1-types.md), and the run
is in `camcraft-plugin-wasm` (docs/decisions/4831-plugins-2-wasm-host.md).

- **The plugins folder.** `CAMCRAFT_PLUGINS` (an absolute folder), else `<platform data
  folder>/camcraft/plugins`: the same order as the user machines folder (#287) and the user posts
  folder. One plugin is in `<plugins>/<id>/`. The approvals are in `<plugins>/.grants/<id>.json`. A
  listing does not read a name that starts with a dot.
- **Check and review.** `plugin check <dir>` reads `plugin.json` and the component that it names (no
  symbolic link, the size limits of slice 1), parses the manifest, compares its `min_host_version` with
  this CamCraft, and compiles the component to check its imports and its export
  (`camcraft_plugin_wasm::check_component`). None of its code runs. A component that imports a network
  interface is refused here, before an install. The review gives the id, name, version, the approval
  hash, the entries (kind, label, extensions, result formats, `file_first`, and why an options form is
  not drawn), the permissions (network is always false), the five limits, and the files of the folder
  that an install does not copy.
- **Install.** Folder only in v1: the workspace has no zip crate. (The kernel has a small ZIP reader of
  its own for `.sc` designs; a zip install is a later decision.) `install` copies exactly the two hashed
  files, `plugin.json` and the component, from the bytes that were checked, into a hidden staging
  folder, flushes each file and renames the folder to `<plugins>/<id>/`. A failure removes the staging
  folder. An id that is installed is refused: the user removes it first. An approval left from an earlier
  install of that id is removed, so that the listing says "not approved". `--dry-run` gives the same
  review and the hash, and writes nothing.
- **Approve.** `approve <id> --hash <hex>` stores a grant for the installed package only when the hash is
  exactly the hash of its bytes. The grant can only narrow the manifest's limits, and it gives the input
  folder only when the manifest asks for it (`Grant::effective`). A new or changed package is off: it
  has no grant for its hash.
- **List.** Each plugin: id, name, version, entries, `approved` (true only for a grant of the bytes on
  disk) and `hash`: `ok`, `stale` (a grant for other bytes: a byte changed after the approval) or
  `not approved`. A folder that does not read is listed with its problem.
- **Remove.** Deletes `<plugins>/<id>/` and its grant. An id is checked with `is_plugin_id` before it
  becomes a path, so `../x` is refused.
- **Import with a plugin.** In this order:
  1. The installed package and its grant. No grant is "not approved". A grant of other bytes is refused
     before the component is read ("changed after it was approved").
  2. The entry must exist, and the file's extension must be one that the entry lists.
  3. The model name (given, or the file's stem) must not be in the document: an import with a plugin
     only adds a model.
  4. The file must be at most `import::MAX_FILE_BYTES`, the limit of a model import. It is read through
     `FileSource` (no symbolic link).
  5. `run_importer` runs the plugin with the grant's limits.
  6. `ModelFormat::sniff` finds the format of the model bytes by their content (the STEP keyword, the
     STL layout, the OBJ keywords, the ZIP signature of a `.sc` design). Bytes in no known format are
     refused. A format that the entry does not declare in `formats` is refused by name.
  7. The bytes go through `ImportModel::from_bytes_in` with a file name of that format: the same door,
     size cap, format reader, finite-mesh gate and `MAX_FACETS` cap as a built-in import. So a plugin
     can never put a model into the document that the built-in import refuses.
  8. One undo step: `History::execute` of that `ImportModel`.
  9. The answer: model, facets, plugin, version, entry, format, the plugin's loss report, its log, the
     import notes, and `reduced_fidelity` as `import_model` gives it.
- **Browser build.** On `wasm32` each plugin call refuses with "plugins run in the desktop app only".
- **CLI.** `camcraft-cli plugin check <dir>`, `list`, `install <dir> [--dry-run]`,
  `approve <id> --hash <hex> [--limits <json>] [--input-folder]`, `remove <id>`, and
  `import <id>.<entry> <file> [--options <json>] [--name <model>] [--save <project.camproj>]`. The import
  runs in a new document; `--save` saves it as a new project and never replaces a file: the name is
  checked before the plugin runs, and `project::save_new` publishes the file only while the name is still
  free (a hard link of the finished temp file), so a file that another process creates during the run is
  kept. The answer is JSON on stdout; a refusal is
  exit 1, a wrong command line exit 2. The lane is in `HELP_LANES`, so `plugin --help` and the CLI skill
  name it.
- **MCP.** `list_plugins`, `check_plugin`, `install_plugin` (`dry_run`), `approve_plugin`,
  `remove_plugin`, `import_with_plugin {plugin, entry, path, options, name}`. In a live app session the
  app asks the user first: `GateKind::FilePathAccess` for `install_plugin`, `approve_plugin` and
  `import_with_plugin` (as `import_model`), and `GateKind::FileWrite` for `remove_plugin`, which deletes
  files. The skill (`.claude/skills/camcraft-mcp/SKILL.md`), the guide
  (`site/content/guide/automate/mcp.md`) and the generated reference (`docs/agents/mcp-tools.md`) list the
  six tools. `.agents/skills/camcraft-mcp/SKILL.md` and `GEMINI.md` hold no tool list by design, so they
  did not change.

**New edges between our crates.** AGENTS.md "No new dependency between our crates without a decision".

- `camcraft-app -> camcraft-plugin` (all targets). Imported items: `Package`, `Grant`, `LimitGrant`,
  `PluginError`, `Version`, `ModelFormat` (with `sniff`), `read_package`, `left_out`, `installed_dir`,
  `install_copy`, `read_grant`, `write_grant`, `remove_grant`, `review`, `review_limits`. The caller
  cannot pass these in: the app must read the manifest, the grant and the hash with the same types that
  the host checks them with.
- `camcraft-app -> camcraft-plugin-wasm` (a target dependency for `cfg(not(target_arch = "wasm32"))`
  only, so the browser build links no wasmtime). Imported items: `run_importer`, `check_component`,
  `FileSource`, `RunControl`, `LogLevel` (and `ImportOutput` as the result of `run_importer`). The run
  cannot be passed in as a value: it is the WebAssembly runtime.
- What rebuilds: a change of `camcraft-plugin` rebuilds `camcraft-plugin-wasm`, `camcraft-app` and each
  crate that depends on `camcraft-app` (`camcraft-ui`). A change of `camcraft-plugin-wasm` rebuilds
  `camcraft-app` and `camcraft-ui` on native targets.
- Binary size: the desktop binaries now link wasmtime (about 13.6 MB more, stripped, from the
  measurement in docs/decisions/4831-plugins-2-wasm-host.md).
- Dev-dependency: `wat` (already in the workspace for `camcraft-plugin-wasm`) for `camcraft-app` on
  native targets. The test components are WebAssembly text from the recorded template
  `crates/plugin-wasm/tests/runtime/importer.wat`; no `.wasm` file is kept.

**Changes to slice 1 and slice 2 in this change.** `ModelFormat::sniff` and `is_plugin_id` in
`camcraft-plugin`; `check_component` in `camcraft-plugin-wasm` (the compile and the import check of a
run, without a run).

**The example plugin.** `examples/plugins/off-importer/`: a guest crate with its own `[workspace]`, so
that the main workspace does not build it. It reads the public OFF mesh text format (`OFF`, `COFF`,
`NOFF`, `CNOFF`; polygon faces fan-triangulated), writes ASCII STL through `model.write`, declares
`formats: ["stl"]`, and reports dropped colours, normals and faces with no area in its loss report. It
is built with `wit-bindgen` (guest bindings of `crates/plugin/wit`) for `wasm32-unknown-unknown`, and
`wasm-tools component new` makes the component. Its README has the commands. Its `Cargo.lock` is kept,
so that the example builds the same each time.

- Not in the gate and not in a `build.rs`: a build of the example needs `wasm-tools` and the wasm32
  target, which is a change of the scripts and of the gate machines. That is for the maintainer to
  decide (flagged). Until then the app tests use `.wat` components, and the example's own `cargo test`
  runs its OFF reader and STL writer on the host.
- A change under `examples/` makes the quick gate run the shipped-example suites
  (`xtask/src/example_suites.rs`, #3521). An edit of the example plugin does that too. A narrower
  prefix for `examples/plugins/` is a later xtask change.

**Considered and dropped.**

- Install over an installed id: dropped for v1. The user removes the plugin, then installs the new one,
  and approves its new hash. A replace flag can come later.
- Import with a plugin as an update of a model of the same name (as `import_model` does): dropped for
  v1. A name in use is refused, so a plugin never changes a model that the user has.
- Copy each file of the package folder: dropped. Only the two hashed files run; other files (a README,
  sources) are named in the review as not copied.
- Find the format of the model bytes by a name that the plugin gives: dropped. The content decides, so
  the plugin cannot name one format and give another.

**Tests.** `crates/app/tests/mcp/plugins.rs`, `plugin_cli.rs` and `plugin_fixture.rs` (in the `mcp`
directory suite): an approved importer adds a model as one undo step, and undo and redo remove and add
it; an unapproved plugin and another hash are refused; one changed byte of the installed component makes
the approval stale; bytes in an undeclared format are refused; a NaN vertex and a binary STL head over
`MAX_FACETS` are refused by the built-in import; a dry run gives the hash and writes nothing, and a
component whose start function traps passes the review (no code runs) and fails when it runs; an approval
can only narrow; remove deletes the package and its grant and refuses an id that names a path; a network
import is refused at check and install; the live gate kinds; and the CLI end to end (check, dry run,
install, list, approve, import with `--save`, the saved project opened again, remove) and its exit codes.
`camcraft-plugin` has the sniff and id tests; `camcraft-plugin-wasm` the `check_component` test. The
adapter checks were broken one at a time (no approval check, no format check, a dry run that copies), and
their tests went red; then the code was put back.

**Provenance.** The install, review, approval and listing flow has the shape of SolidCraft's published
plugin documentation (tangency-labs, MIT OR Apache-2.0: `docs/plugins.md`, at a5f6bd36f5). No code was
copied; each file is written fresh. The folder rule is CamCraft's own (#287). The content marks of the
formats are from ISO 10303-21, the public STL description, the Wavefront OBJ keywords and PKWARE's
APPNOTE.TXT.

**Cost to change later.** The folder layout and the grant file are host policy, not contract: a change
needs a move of the installed plugins and their grants. The MCP and CLI names are user-facing.
