## #8278 - One shared library folder, and a library write that reads again when the file changed

**What was decided:**
- One setting, **Shared library folder** (Settings > Tools and import, key `sharedLibraryDir` of `prefs.json`). The machines, the posts, the fixtures and the cut recipes each take a folder of their name in it (`machines`, `posts`, `fixtures`, `recipes`). For each library the order is: its own environment variable, then the shared folder, then the default folder of the system.
- The folder is a setting of the process (`camcraft_app::shared_folder`), as the environment is. The UI sets it when it reads the preferences. The stores' `user_dir()` read it, so each reader (the windows, the live MCP server of the UI) follows it without a new parameter.
- A library edit (fixtures, cut recipes, tool components) goes through `library_write::update`: it reads the file one time, gives that text to the edit, and compares the file again just before the rename. The edit does not read the file itself, so the content that it changed is the content that was compared. If the file changed, the edit runs again on the new content, at most 5 times; after that the write is refused by name. The compare before the rename reads the file piece by piece against the bytes that were read (`still_holds`), so it keeps no second copy of the library in memory: the peak is the file as read, the parsed library and the new text.
- The temp file name of a library write carries the process number, a counter and the clock, and the temp file must be a new file (`create_new`): a name that is taken is refused and the file of the other writer is not touched. The saves of a machine file and of a post file stage their temp file the same way (`machine::store::write_library_file`, `write_atomic_new`). The other files that `write_atomic` saves (preferences, recent files, view settings, projects) keep the temp name of the thread: they are files of one PC, and a temp file that a crash left behind is written over by the next save.
- A path in a shared folder that is not there is refused by name before a read and before a write (`shared_folder::check_available`), in the three library stores and in the atomic writer that machines and posts use. Nothing makes the folder again. The two folder scans say it too: the machine list gets one row for the `machines` folder with the refusal (the pane's way to show a file that it can not read), and `post_store::user_files` returns the refusal, which MCP `list_posts` gives as `user_problem`.
- A change of the folder closes the open windows that list a library of the old folder: the fixture library windows (save and insert) on the State, and the cut recipe windows through the number `shared_folder::changes`. Their Delete, Rename and Replace find the library file again at the click, so a row of folder A could act on the entry of the same name in folder B.
- The folder scans of the machines and the posts do not list a file whose name has `conflicted copy` or `.sync-conflict-` in it (`shared_folder::is_conflict_copy`). Those are the two usual names of the second copy that a sync service makes.
- The row's help and the guide say that nothing is copied, and that the posts of the shared folder are for the MCP tools: the post library of the Post process window lists the installed `posts` folder and the posts of the session, as on `main`.

**Why:** the issue asks for the smallest thing that lets two PCs use the same libraries: one place to set, and no lost entry. One folder is one row to explain and one path to type on each PC; the four variables stay for a person who wants one library in a different place. A comparison of the content needs no clock and no lock, so it is the same on a local disk, a network drive and a sync folder.

**Considered and dropped:**
- One setting for each library (four rows, four preference keys, four setters). More to set on each PC, and the variables already give that freedom.
- A lock file beside the library. A crash or a dropped connection leaves the lock behind, and a sync service does not carry a lock between two PCs in time. A stale-lock rule needs a clock that two PCs share.
- The modification time as the "did it change" test. Network file systems round it (to 1 or 2 seconds on some), so two saves in one second look the same.
- A parameter for the folder on each caller of `user_dir()`. About 10 call sites in two crates, and the MCP tools have no path to the UI preferences.
- A copy of the old libraries into the new folder, as #5396 does for My library. Machines and posts are folders of files with their own names, and a copy into a folder that a second PC already filled needs merge rules. The guide says to copy the files by hand.
- The posts of the shared folder in the post library of the Post process window. It is a change of that window (a third source beside the installed folder and the session), and `main` has the same gap for the user posts folder. It is a separate change.
- A read of the open library windows again after a change of the folder, in place of the close. The save window holds a question ("Replace?") that was asked about the old folder; a close has no such state to repair.
- A row in the machine list for each conflict copy. The copy keeps the name of its machine inside the file, so the list would show two machines of one name.

**Not changed:**
- The tool component library (My library) keeps its own setting (#5396) and its variable. Its writes get the same read-again check.
- The cutting tools of a job stay in the project file. There is no user library of cutting tools to put in the folder (#8155 asks for one). Export and import of `.camtools` stay the way to move them.
- A machine and a post are one file each. Two PCs that save different machines do not write the same file, so they get no read-again check. Two PCs that save the same machine at the same moment: the last one stays.
- A headless run (`camcraft-cli`) reads no preferences. It follows the variables only.
- A sync service that gives its second copy a name without `conflicted copy` or `.sync-conflict-`: that copy is listed as a machine or a post of its own. The fixtures, the cut recipes and the tool components are one file with a fixed name each, so a copy of that file is never read.
- A library file over the read limit of a library (1 GiB), or a path that is no regular file, is refused before an edit. The fixtures and the tool components refused it before this change; the cut recipes do now too.

**Limit, stated:** the comparison and the rename are two steps. A save by the other PC exactly between them is still lost. Before this change the window was the whole read-change-write.

**Not known, needs a run on such a drive:** a mount point that stays as an empty local folder after the drive is gone (the folder is then there, and the libraries read as empty), and the time that the Machines pane takes on a slow network drive (the scan runs in the frame).

**Cost to change later:** `shared_folder.rs` and `library_write.rs` (two small modules), one line in each of four `user_dir()`, one preference key. A lock, or one setting for each library, can be added without a change of the file formats.
