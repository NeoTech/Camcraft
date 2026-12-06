# OFF mesh importer: an example CamCraft plugin

This plugin reads OFF (Object File Format) mesh text files. CamCraft does
not read OFF itself. The plugin gives the model to CamCraft as ASCII STL
bytes. CamCraft then reads those bytes with its own STL importer and its
own checks, as it reads an STL file.

- Header: `OFF`, `COFF` (vertex colours), `NOFF` (vertex normals) or
  `CNOFF`. The vertex, face and edge counts follow on the same line or on
  the next line. `#` starts a comment.
- Faces with more than 3 vertices become triangles, as a fan from their
  first vertex.
- An STL model has no colours and no vertex normals. The loss report says
  how many were dropped. Triangles with no area are left out and counted.
- Option `scale` (a number over 0, default 1) multiplies each coordinate.
- A broken file is refused with `invalid-input` and the field, for
  example `faces[2]: vertex index 9 is out of range (8 vertices)`.
- Limits in `plugin.json`: 10,000,000,000 fuel, 60 s, 256 MiB, 4,096 host
  calls. The default fuel of 10,000,000 is not enough for a mesh of a few
  hundred faces: the text read and the STL text write cost fuel for each
  number. With these limits a 20,000-triangle file imports in about 0.2 s.

This crate is not part of the main workspace (it has its own
`[workspace]`). The main build and the gate do not build it.

## Build

You need the Rust target `wasm32-unknown-unknown` and `wasm-tools`
(Bytecode Alliance):

```sh
rustup target add wasm32-unknown-unknown
cargo install wasm-tools --locked
```

From this folder:

```sh
cargo build --release --target wasm32-unknown-unknown
wasm-tools component new target/wasm32-unknown-unknown/release/camcraft_off_importer.wasm \
    -o package/off_importer.wasm
```

The `package/` folder is then the plugin package: `plugin.json` and
`off_importer.wasm`. The guest bindings come from the one WIT file of
CamCraft, `crates/plugin/wit/plugin.wit`, through `wit-bindgen`.

The OFF reader and the STL writer have unit tests that run on the host:

```sh
cargo test
```

## Install and use

```sh
camcraft-cli plugin check package
camcraft-cli plugin install package --dry-run    # shows the review and the approval hash
camcraft-cli plugin install package
camcraft-cli plugin approve off-importer --hash <the hash from the review>
camcraft-cli plugin import off-importer.off cube.off --save cube.camproj
```

A new plugin is off until you approve its exact hash. If one byte of the
installed package changes, the approval is stale and the plugin is off
again. Through MCP the same steps are `check_plugin`, `install_plugin`,
`approve_plugin`, `list_plugins` and `import_with_plugin`.

## Provenance

The OFF format is from its public description (the Geomview OFF file
format documentation). The ASCII STL form is from the public STL
description (3D Systems' StereoLithography Interface Specification). All
code here is written fresh for CamCraft. Licence: Apache-2.0.
