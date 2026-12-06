## #5891 - post.exe writes its files through a temp file and a rename

**Decided:** A new `camcraft_post::atomic_write` module writes the program, the `--log` file and the `--trace` file of `post.exe` to a sibling temp file (`.post-write-<pid>-<n>.tmp`), flushes and syncs it, and renames it over the destination. A failure deletes the temp file, keeps the old file and exits non-zero with an error that names the path. A read-only destination, a directory and a dangling symlink are refused by name. A symlink to a file keeps its link and its target is replaced. On unix the old file mode is copied to the new file. No new dependency: the module uses `std` only.

**Why:** At baseline `bd4890b60b1e797a082f8aaac455b40681c7a836`, `std::fs::write` truncates the old program first. A write that fails part-way (full disk, file-size limit) leaves a partial NC program under the old name. The rules match PR #5885 for the app's posting writers (#5852). `crates/post` cannot depend on `crates/app`, so the writer is a small fresh copy of the idea.

**Considered and dropped:** Sharing one writer with `crates/app` needs a lower crate that both use; none exists, and a new crate or dependency needs its own decision. A temp name based on the destination name can pass the 255-byte limit for a long name; a fixed short temp name cannot. A directory fsync after the rename is not done: the old file stays valid until the rename, and the new file is synced before it.

**Cost to change later:** Moving the module into a shared crate later is a file move and an import change in `post.rs`.
