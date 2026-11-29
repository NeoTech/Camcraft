## #2074 - MCP post tools: list_posts, select_post, preview_post, save_post_script

**Decided.** The MCP server gets four post tools in
`crates/app/src/mcp/post_tools.rs`, with the user posts folder in
`crates/app/src/mcp/post_files.rs`:

- `list_posts` lists each built-in post (registry name, the machine kinds
  that `posting::post_serves` gives it, and the manifest fields
  `description`, `programUnits`, `extension`, `declaredOptions`) and each
  `.cps` file of the user posts folder (the same fields, and `serves` as the
  manifest states it, or `null`). A script that does not load gives a
  `problem`, never a guessed field.
- `select_post` runs `SelectPost` through the session History: one undo
  step, with the command's own front-door checks.
- `preview_post` runs the engine on a built-in preview sample (on the
  default VMC) or on the document stream. It writes no file. A script failure is an `ok: false` answer with `errors`,
  not a tool error, so that an author sees the 1-based line in the script.
- `save_post_script` writes a plain file name into the user posts folder.
  With `overwrite: true` it uses `machine::store::write_atomic` (rename).
  Without it, it uses `machine::store::write_atomic_new`: a hard link
  publishes the staged file, so a file that appears between the check and
  the write is never replaced. A folder without hard links (FAT/exFAT,
  some network shares) gives a visible I/O error for that save. Dropped:
  a check-then-rename, which can replace a file that appears in between.

**The user posts folder** is `CAMCRAFT_POSTS`, else
`<platform data dir>/camcraft/posts`. This is the order of the user
machines folder (`CAMCRAFT_MACHINES`, the #287 decision). No folder existed
before: the GUI reads `.cps` files from any path. A later GUI picker can
use the same folder.

**A save must load and run first** (on an empty stream, as `SelectPost`
validates a file). A broken script is not written. Dropped: save any text.
That would put files in the folder that `select_post` then refuses.

**Live sessions ask first.** `save_post_script` is a `FileWrite` and
`select_post` is a `LimitEdit` in `mcp::live::requires_approval`, as
`save_project` and `set_setup_post` are. `preview_post` with `path` is a
`FilePathAccess` by the general rule. `preview_post` with `source` and
`list_posts` change nothing and need no approval.

**Tests point the folder at a temp folder** through a hidden
`Server::set_user_posts_dir` hook (an `Env` field), as
`Server::hold_generations` does for its test. Dropped: set `CAMCRAFT_POSTS`
in the test process. `std::env::set_var` is `unsafe` in edition 2024, and
the tests of one binary run in parallel.

**An empty document refuses a document preview** ("no operations to
post"), the same refusal that `post` gives. The samples are the way to
preview a script without a job.

**A document preview reads the program's mount, not the active setup.**
`posting::program_context` gives the machine and the setup that the
single-file post reads: the first setup of the program's one mount, and
that mount's machine, checked as #2319 checks it. An empty active machine
does not change the preview. A program over two mounts, or an Output
choice that the combined file refuses, is refused with the post's own
text. Dropped: read the active setup. That gave a program that `post`
does not write.

**A document preview passes the gate of `post`.** The preview gives a
script on the document the same treatment as `post` with that script
(`posting_preview.rs`, one `gate` function that the two call):

- The streams are grouped by machine, so the re-clamp stop between two
  setups with different saved posts is in the preview too (#1532).
- The verification report (gouge, collision, simulation), the
  machine-kind checks (#1190, #1232) and the WCS checks (#760, #196) run
  first. A blocked program is refused with the text of `post`, and no
  program is returned.
- Engine warnings give `ok: false` with the warnings and no program, as
  `post` writes no program with warnings.

**A document preview takes no input that `post` does not take.** The
gate judges the machine of the program's mount. A `machine` name on a
document preview is refused ("machine applies to a sample only"), so the
engine never runs a program for a machine that the gate did not judge.
`post_options` stays: `post` takes the same overrides through the script
API. Dropped: run the gate against the named machine. That gives a
program for a machine that no setup of the document has, which `post`
never writes.

A sample preview has no gate and keeps its program with warnings: it is
a tool for the script author, not a program for a machine. Dropped: an
ungated document preview. A live session needs no approval for a preview
with `source`, so an agent could copy a program that `post` refuses to a
machine.

**Cost to change later.** The folder and the file-name rule are in one
small file. A GUI that saves posts can move `post_files.rs` out of `mcp/`
with no change to the tools.
