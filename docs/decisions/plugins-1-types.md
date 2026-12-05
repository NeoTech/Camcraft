## plugins-1 - camcraft-plugin: the types of WebAssembly plugin packages (no runtime)

No issue number yet. This file gets the number of its issue before the PR opens.

**What was decided.** A new leaf crate `camcraft-plugin` (`crates/plugin`) holds the types of a plugin
package. It runs no plugin code and has no `camcraft-*` dependency.

CamCraft owns its plugin contract: the WIT package `camcraft:plugin@0.1.0` and the `plugin.json` manifest.
The contract has the shape of SolidCraft's published plugin system where that shape fits CamCraft
(credit below). CamCraft does not copy SolidCraft's WIT file and does not depend on its crates. A plugin
moves between the two hosts with a small, mechanical change. One shared contract is an easy later step if
the maintainers of the two projects want it.

The crate has:

- `parse_manifest`: the strict parse of `plugin.json`. Each refusal is
  `PluginError::InvalidManifest { field, why }`, and `field` is the path of the field
  (`runtime.entries[0].kind`).
  - A key that one object gives two times is refused by its path ("is given two times; plugin.json must
    not repeat a key"). Keys are compared after their escapes are read (`"name"` is `"name"`). The
    first read is a serde `DeserializeSeed` walk (`json_scan.rs`) that also keeps the written key order.
    Reason: `serde_json` keeps the last of two equal keys and drops the first without a word, so the
    install review could show a value that does not run (decision of 2026-11-30).
  - An unknown field is refused ("unknown field").
  - A field or kind that SolidCraft's manifest has and CamCraft does not run is refused by name: "this
    host does not run `<field>`". These are `shaders`, `themes`, `updates`, `runtime.commands`,
    `runtime.listeners`, `runtime.ribbon_groups`, `runtime.ui`, `runtime.data_format`, the entry fields
    `dialog_hook`, `job`, `model_group`, `needs_plugin_data`, a slot's `model_group`, the kinds `command`,
    `exporter` and `machine` (kinds that later issues add), and an `effect` other than `open`. A package that uses one of them is never run with
    that part dropped. One exception: an empty `runtime.commands` list is accepted, because it asks for
    no app command, so that a ported importer can keep `"commands": []`. A list with items is refused.
  - Top level: `id` (1 to 64 lowercase letters, digits and hyphens, no hyphen at the start or the end),
    `name` (1 to 80 characters), `version` (strict `major.minor.patch`), `description` (optional, at most
    240), `min_host_version` (optional, strict `major.minor.patch`: the oldest CamCraft version),
    `capabilities` (1 to 16), `optional_capabilities` (0 to 16), `extensions` (a free JSON object that the
    host keeps and does not read), `runtime`. Texts have no control characters.
  - Capabilities: `name@major.minor`, a patch number can follow (`formats@0.1.2`) and changes nothing. A
    name is listed one time across the two lists. The host has `formats@0.1`. While the major version is
    0, the minor version must be equal; from 1.0 the host serves each older minor of the same major. A
    required capability that the host does not serve is `PluginError::Unsupported` ("update CamCraft or
    the plugin"). An optional capability must be well formed; the host gives only the ones that it serves
    (`Manifest::granted_capabilities`). An importer must list `formats` in `capabilities`.
  - `runtime`: `module` (one lowercase `.wasm` file name, no folder part), `entries` (1 to 32, distinct
    names, one kind), `limits`, `permissions` (`input_folder`; `net` must be absent or false).
  - Entry: `name`, `kind` (`importer` only), `extensions` (1 to 32, lowercase letters and digits, no dot),
    `formats` (CamCraft's own field, below), `label` (optional, at most 80; empty means the plugin's name),
    `effect` (optional, `open` only), `input_schema`, `input_property_order`, `file_first` (a flag),
    `slots` (at most 16 objects `{kind: menu | ribbon, name, label?}`).
  - `formats`: 1 to 4 distinct names of the result formats that the importer gives through `model.write`:
    `stl`, `obj`, `step`, `sc`. An unknown name is refused, and the refusal lists the four names. Reason:
    the install review shows what the plugin gives before any of its code runs.
  - `input_schema`: a JSON object. The host checks it against the subset that a dialog can draw
    (`type: object`, `properties` of the types boolean, integer, number, string, or a string `enum`). A
    schema outside the subset is kept and flagged `Drawable::No(reason)`. The annotations are
    `x-camcraft-*`. The one annotation is `x-camcraft-field-order: "declared"`; another value, or an
    unknown `x-camcraft-*` name, is refused. An `x-solidcraft-*` annotation is kept and makes the schema
    `Drawable::No`, with a text that names the `x-camcraft-*` prefix.
  - `input_property_order`: the property names of each object schema in their written order, by the JSON
    Pointer of the object schema ("" is the root). The host takes it from the written text when the
    manifest does not give it. A given order is checked: each key points to an object schema with
    `properties`, and each name is one of its properties, one time.
  - `runtime.limits`: `fuel`, `memory_mib`, `deadline_ms`, `host_calls`, `stack_kib`. Defaults:
    10,000,000 fuel, 64 MiB, 5,000 ms, 256 host calls, 512 KiB. Importer ceilings: 10^12 fuel,
    4,096 MiB, 600,000 ms, 1,048,576 host calls, 16,384 KiB. The stack ceiling is 16 MiB because
    SolidCraft's published notes say that a real decoder needed about 16 MiB of stack; the default stays
    512 KiB. A value over the ceiling is
    `OverCeiling { limit, requested, allowed }`. A value of 0 is refused.
  - Hard limits: component 64 MiB, JSON in or out 1 MiB, manifest 64 KiB (checked before the parse),
    one `source.read` or `model.write` chunk 1 MiB, model bytes 256 MiB in all, 4,096 loss report items.
- `LossReport::parse`: the loss report that an importer returns: `summary` (at most 240 characters),
  `items` (at most 4,096: `severity` info, degraded or dropped; `title`, `subject`, `message` (1 to 1,024),
  `code`), `details` (free JSON). No other field. A wrong report is `InvalidInput`.
- `approval_hash`: SHA-256, as lowercase hex, over the domain tag `camcraft-plugin-approval-v1\0`, the
  manifest length as 8 bytes little-endian, the manifest bytes and the component bytes. This is the order
  of the parts that SolidCraft's runtime documentation gives ("SHA-256 of a domain tag, the manifest byte
  length, exact manifest bytes, and exact component bytes"). The component is the last part, so the
  manifest length is enough to keep two different packages from one hashed text.
- `Package`: the manifest bytes, the component bytes and their hash. The bytes that are hashed are the
  bytes that run.
- `Grant`: the stored approval (`plugin_id`, `approved_hash`, `limits`, `input_folder`), with serde and
  `deny_unknown_fields`. `Grant::allows(hash)` is true only for the exact hash. `Grant::effective`
  refuses another plugin id, a changed package, a granted limit over the manifest's value
  (`OverCeiling`) and an input folder that the manifest does not ask for. A new plugin has no grant, so it
  is off until the user approves its exact hash.
- `PluginError`: permission-denied, invalid-manifest {field, why}, invalid-input, limit-exceeded
  {limit, allowed}, over-ceiling, trap, cancelled, unsupported, import-failed. Each `Display` text is
  plain English, for example `limit exceeded: fuel 10000000`.
- `crates/plugin/wit/plugin.wit`: the package `camcraft:plugin@0.1.0`. Interfaces: `types` (`json`,
  `field-failure`, `plugin-error`: permission-denied, limit-exceeded, invalid-manifest(field-failure),
  invalid-input(field-failure), trap, cancelled, unsupported), `log` (`log(level, message)`, levels
  debug, info, warn, error), `control` (`progress(fraction, message)`, `cancelled`), `clock` (`now`),
  `source` (`file-info {name, size}`, `read(path, offset, len)` with "" for the file and `len` up to 1 MiB,
  `size(path)`, `resolve(path)`), `model` (`write(bytes)`), `importer`
  (`import-file(entry, file-info, options) -> result<json, plugin-error>`, the json is the loss report).
  World `importer-plugin`: imports log, control, clock, source, model (and types through `use`); exports
  importer.

**Where CamCraft differs from SolidCraft's shape, and why.**

| Point | SolidCraft | CamCraft | Why |
|---|---|---|---|
| WIT package | `craft:plugin@0.2.0` | `camcraft:plugin@0.1.0` | The two projects have different owners. CamCraft's maintainer accepts CamCraft's contract first. |
| Result interface | `design.write` (a SolidCraft design) | `model.write` (STEP, STL, OBJ or `.sc` bytes) | CamCraft reads these four formats through its own import gate, with one `ImportModel` undo step. |
| `evaluate` | in the importer world | left out | Its commands are SolidCraft commands. CamCraft has no read-only session for a plugin yet. |
| Result formats | none | entry `formats` | The install review shows the formats that the plugin gives. |
| Capability names | `formats@0.2`, `commands`, `evaluate`, ... | `formats@0.1` only | Only the importer world is served. |
| `min_host_version` | the oldest SolidCraft | the oldest CamCraft | Each host reads its own version. |
| Schema annotations | `x-solidcraft-*` | `x-camcraft-*` | Each host names its own. A SolidCraft annotation is kept and named, not read. |
| Command, exporter, machine-connection, UI, storage, shader, theme and update parts | run | refused by name | CamCraft v1 runs importers only, and it has no updates from GitHub releases. Refusal by name prevents a silent drop. |
| `runtime.commands` | the app commands that the plugin may run | an empty list is accepted; a list with items is refused by name | An importer runs no app commands. A ported importer can keep `"commands": []`. |
| `clock.now` | the host's clock | milliseconds since the run started | An importer needs only times for its own measurements; the date tells it nothing that it needs. |
| Approval hash tag | SolidCraft's own tag | `camcraft-plugin-approval-v1\0` | The order of the parts is the same. The tag value is not in SolidCraft's published documentation, so the two hosts give different hashes for one package. An approval stays per host. |
| Limits | fuel, memory, deadline, host calls, stack; `stack_kib` optional | the same names; each limit optional, with CamCraft's defaults and ceilings | CamCraft keeps the defaults and ceilings of slice 1. |
| Duplicate keys | not documented | refused by path | See above. |

**Why one leaf crate.** The manifest, the limits, the errors and the approval are in one leaf crate, so
that the review of the types is separate from the review of
the WebAssembly runtime (slice 2), and so that `app` can read a manifest without a runtime. The parse is a
field-by-field walk over `serde_json::Value` and not a `#[serde(deny_unknown_fields)]` struct, because the
refusal must name the field by its path; serde's error text does not give the path as data.

**Outside dependency.** `sha2 = "0.11"` (RustCrypto, MIT OR Apache-2.0, pure Rust). It is new in the
workspace `[workspace.dependencies]`, with a licence comment. It is not a new crate in the tree:
`Cargo.lock` already has `sha2 0.11.1` as a direct dependency of `secret-service` (the keyring store of
#1945); the lock gets only the `camcraft-plugin` row. The notice is in the "AI provider transport"
section of `assets/ui/LICENSES.md`, which names the RustCrypto `sha2` crate. A new dependency in the
workspace manifest needs the `needs-maintainer` hold. `serde` was already a dependency of the crate; the
duplicate-key walk uses only its public `DeserializeSeed`, `Visitor`, `MapAccess` and `SeqAccess` traits.

**Considered and dropped.**

- Use SolidCraft's WIT and manifest unchanged: dropped on 2026-11-30. The two projects have different
  owners, and CamCraft's maintainer accepts CamCraft's contract first. CamCraft owns its contract.
- A depend on SolidCraft's `craft-plugin` crate: dropped. Its WIT and payloads are SolidCraft designs.
- `serde_json` with the `preserve_order` feature for the property order: dropped. It changes the map
  type for each crate of the workspace, and it does not find duplicate keys.
- `semver` crate for the versions: dropped. The rule is a strict `major.minor.patch` without
  pre-release or build parts; that is 15 lines.
- A hand-written SHA-256: dropped. A hash for a security approval must be a reviewed implementation.
- `ring::digest`: dropped. It builds C and assembly code, and it does not build for
  `wasm32-unknown-unknown` without a C toolchain. `camcraft-plugin` builds for wasm32
  (`cargo check -p camcraft-plugin --target wasm32-unknown-unknown` is clean).
- A metadata-only package (no `runtime`): dropped. Each CamCraft plugin runs a component.

**Provenance and credit.** The shape of the contract (the interface and function names and signatures,
the manifest field names, the loss report, the capability rule, the limit names, the order of the hashed
parts, the no-network and no-WASI rules) is from SolidCraft's published plugin system (tangency-labs,
MIT OR Apache-2.0: `crates/craft-plugin/wit/plugin.wit`, `crates/craft-plugin/src/lib.rs`,
`docs/plugins.md`, `docs/plugin-runtime.md`, at a5f6bd36f5). No code or text was copied: each file of
`crates/plugin` is written fresh. The version form is the core form of Semantic Versioning 2.0.0. The
schema keywords are a subset of JSON Schema 2020-12; JSON Pointer is RFC 6901; JSON is RFC 8259.
SHA-256 is FIPS 180-4.

**Gate.** The crate joins the lists of `xtask/src/plan.rs` (`ALL_CRATES`, `BATCH_CRATES`, `CLIPPY`) in
the slice 2 change (docs/decisions/plugins-2-wasm-host.md). Then `cargo xtask gate quick` runs its tests.

**Cost to change later.** The WIT package is version 0.1.0. A change of the interface is a new minor
version (`formats@0.2`), and the host can serve the two versions. A change of the approval framing or
tag invalidates each stored grant, and each plugin must be approved again.
