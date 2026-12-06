# 5836 - wasm build lane outside release.yml

Decided unattended by worker-5836 (effort:low).

- **Where:** a `wasm` job in `post-merge.yml`. AGENTS.md permits only `workflow_dispatch`, the release tag
  push and the post-merge push to main as triggers, with self-hosted jobs only, so a PR lane (the issue's
  first idea) is not allowed without the maintainer. The post-merge job needs no new trigger.
- **Runner:** `[self-hosted, camcraft-post-merge]`, no hosted minutes. The runner needs clang-18, llvm-ar-18,
  curl, tar and sha256sum; the job fails with a named error if clang-18 or llvm-ar-18 is missing. Maintainer
  to confirm or install.
- **Build:** debug (`web/build-app-wasm.sh`, no `--release`), then `web/check-app-page.sh target/web`.
- **Paths:** a push runs it only when it changes `web/`, `vendor/`, `crates/ui/`, `crates/app/`,
  `Cargo.lock`, `Cargo.toml` or the two workflow files; a dispatch always runs. It yields to a cut with
  `post-merge-skip.sh`, like the gate.
- **Reporting:** independent of `gate` and `report`; it does not touch the rolling "main is red" issue
  (a red run shows in the Actions list). Folding it into the report is a follow-up for the maintainer.
