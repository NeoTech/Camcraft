## #8278 - One shared library folder, and a library write that reads again when the file changed

**What was decided:**
- One setting, **Shared library folder** (Settings > Tools and import, key `sharedLibraryDir` of `prefs.json`). The machines, the posts, the fixtures and the cut recipes each take a folder of their name in it (`machines`, `posts`, `fixtures`, `recipes`). For each library the order is: its own environment variable, then the shared folder, then the default folder of the system.
- The folder is a setting of the process (`camcraft_app::shared_folder`), as the environment is. The UI sets it when it reads the preferences. The stores' `user_dir()` read it, so each reader (the windows, the live MCP server of the UI) follows it without a new parameter.
- A library edit (fixtures, cut recipes, tool components) goes through `library_write::update`: it notes the content of the file before the read and compares again just before the rename. If the file changed, the edit runs again on the new content, at most 5 times; after that the write is refused by name. The temp file name carries the process number, a counter and the clock.
- A path in a shared folder that is not there is refused by name before a read and before a write (`shared_folder::check_available`), in the three library stores and in the atomic writer that machines and posts use. Nothing makes the folder again.

**Why:** the issue asks for the smallest thing that lets two PCs use the same libraries: one place to set, and no lost entry. One folder is one row to explain and one path to type on each PC; the four variables stay for a person who wants one library in a different place. A comparison of the content needs no clock and no lock, so it is the same on a local disk, a network drive and a sync folder.

**Considered and dropped:**
- One setting for each library (four rows, four preference keys, four setters). More to set on each PC, and the variables already give that freedom.
- A lock file beside the library. A crash or a dropped connection leaves the lock behind, and a sync service does not carry a lock between two PCs in time. A stale-lock rule needs a clock that two PCs share.
- The modification time as the "did it change" test. Network file systems round it (to 1 or 2 seconds on some), so two saves in one second look the same.
- A parameter for the folder on each caller of `user_dir()`. About 10 call sites in two crates, and the MCP tools have no path to the UI preferences.
- A copy of the old libraries into the new folder, as #5396 does for My library. Machines and posts are folders of files with their own names, and a copy into a folder that a second PC already filled needs merge rules. The guide says to copy the files by hand.

**Not changed:**
- The tool component library (My library) keeps its own setting (#5396) and its variable. Its writes get the same read-again check.
- The cutting tools of a job stay in the project file. There is no user library of cutting tools to put in the folder (#8155 asks for one). Export and import of `.camtools` stay the way to move them.
- A machine and a post are one file each. Two PCs that save different machines do not write the same file, so they get no read-again check. Two PCs that save the same machine at the same moment: the last one stays.
- A headless run (`camcraft-cli`) reads no preferences. It follows the variables only.
- A "conflicted copy" file of a sync service is not read.

**Limit, stated:** the comparison and the rename are two steps. A save by the other PC exactly between them is still lost. Before this change the window was the whole read-change-write.

**Cost to change later:** `shared_folder.rs` and `library_write.rs` (two small modules), one line in each of four `user_dir()`, one preference key. A lock, or one setting for each library, can be added without a change of the file formats.
