## #3531 - Browser session files

**Decided:** Keep the native quick gate unchanged. Use the existing
`web/build-app-wasm.sh` script for targeted wasm32 UI verification. Keep the
release workflow as the wasm build and page bundle check.

**Why:** The release workflow already builds `camcraft-ui` for
`wasm32-unknown-unknown` and checks the browser page bundle. That build needs
clang, a WASI sysroot, and patched Flecs dependencies. Keeping it out of the
native quick gate avoids adding this toolchain setup to every quick run.
Targeted work can use the existing script, and the release job checks the
resulting artifact.

**Considered and dropped:** Adding a wasm build to the native quick gate was
dropped because it would add the wasm toolchain and dependency patching to a
gate intended for native changes. Adding a separate workflow trigger was
dropped because the release workflow already checks the browser artifact.

**Cost to change later:** A future wasm-specific gate would need to provision
clang and the pinned WASI sysroot, apply the script's Flecs patches, and
define when the job runs. The current release job and build script provide
the starting point for that change.
