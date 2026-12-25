# Starting CamCraft: options and environment variables

Run `camcraft-ui --help` to print every start option and every environment
variable. No window opens. `camcraft-ui --version` prints the version.

An option can follow as `--option value` or as `--option=value`. An option
wins over its environment variable. An option that the program does not know
gives an error that names it. The program does not start in that case.

## Options

| Option | Value | Environment variable | Default | What it does |
|---|---|---|---|---|
| `--help`, `-h` | none | none | off | Print the help text and exit. |
| `--version` | none | none | off | Print the version and exit. |
| `--headless` | none | none | off | Run with no window: a short self-check of the 3D view. With a file, the run opens that file and draws it in place of the sample; a file that does not open fails the run. |
| `--ui` | `<name>` | none | `egui` | Choose the interface. Only `egui` exists. |
| `--gpu-backend` | `dx12`, `metal`, `vulkan` or `gl` | `CAMCRAFT_GPU_BACKEND` | automatic | Try this graphics system first. |
| `--gpu` | part of an adapter name | `CAMCRAFT_GPU` | automatic | Use the graphics card whose name holds this text. |
| `--mcp-port` | port number | `CAMCRAFT_MCP_PORT` | off | Open the MCP server for AI agents on this local port. |
| `--mcp-idle-timeout` | whole seconds (u64) | `CAMCRAFT_MCP_IDLE_TIMEOUT` | `300` | Idle window for live MCP clients and authenticated UI link clients. `0` disables idle expiry. The UI link hello still has its five-second deadline. |
| `--no-activate` | none | none | off | Show the window but do not make it the foreground window. The window that has the focus keeps it. |
| `--minimized` | none | none | off | Start with the window minimized. It does not take the focus and it covers no other window. This also sets `--no-activate`. |
| `--read-only` | none | none | off | Open the project file read-only. Save does not write over the file: it opens Save As, which writes your own copy. The title bar says read-only. Changes are allowed. A model file is imported as usual. |

## Environment variables without an option

| Variable | Default | What it does |
|---|---|---|
| `CAMCRAFT_LOG` | `info` | How much the log says. `RUST_LOG` is the fallback. |
| `CAMCRAFT_CONFIG_DIR` | user settings folder | Folder for the list of recent files. |
| `CAMCRAFT_MACHINES` | `camcraft/machines` in the user data folder | Folder for the user machine files. |
| `CAMCRAFT_POSTS` | `camcraft/posts` in the user data folder | Folder for the user post files. |
| `CAMCRAFT_FIXTURES` | `camcraft/fixtures` in the user data folder | Folder for the user fixture library. |
| `CAMCRAFT_RECIPES` | `camcraft/recipes` in the user data folder | Folder for the user cut recipe library. |
| `CAMCRAFT_COMPONENTS` | `camcraft/components` in the user data folder | Folder for the tool component library (**My library**). |
| `CAMCRAFT_THEMES` | `assets/themes` next to the program | Folder that holds the theme files. |

Each folder variable must hold an absolute path. `CAMCRAFT_CONFIG_DIR` is
not for a shared folder: the files in it hold paths of one PC.

## Libraries on a shared folder

You can keep the user libraries on a network drive or in the folder of a
sync service, so that two PCs use the same libraries.

- **Settings > Tools and import > Shared library folder** sets one folder
  for the machines, the posts, the fixtures and the cut recipes. Each
  library takes a folder of its name in it: `machines`, `posts`, `fixtures`
  and `recipes`. **Default folders** puts the libraries back.
- The setting is kept in the preferences of this PC. Set it on each PC.
- CamCraft does not copy or move a library when you change the folder: the
  machines, fixtures and recipes that you had stay in their old folders, and
  the lists show the new folder. Copy the files of the old folders to the
  new ones if you want them there.
- The posts in the shared folder are for the MCP tools (`list_posts`,
  `select_post`, `save_post_script`). The post library of the
  **Post process** window lists the installed posts; it does not list the
  posts of the shared folder.
- When you change the folder, an open fixture library window or cut recipe
  window closes: its rows were of the old folder. Open it again to see the
  new folder.
- The tool component library (**My library**) has its own setting:
  **Change location...** in the tool library window.
- The cutting tools of a job are in the project file. To use them on a
  second PC, export a `.camtools` file and import it there.
- A library whose variable is set stays where the variable says. A run
  without the window (`camcraft-cli`) reads no preferences: it follows the
  variables only.

For each library the order is: its variable, then the shared library
folder, then the default folder of the system.

When two PCs save to the same library file at the same time, CamCraft keeps
both entries: before it writes, it checks that the file did not change
since it read the file. If the file changed, it reads the file again and
makes the change on the new content. If the file changes five times during
one save, CamCraft writes nothing and says so. The check and the write are
two steps without a lock, so a save by the other PC exactly between the
two steps can still be lost.

Some drives cannot make a hard link (FAT and exFAT drives, some network
drives). CamCraft uses a hard link to save a new post without replacing a
post of the same name. On a drive without hard links it first makes an
empty file of that name and then puts the whole post in its place in one
step. It still does not replace a post of the same name, and the folder
never holds a part of a post. If the drive goes away in the middle of the
save, an empty post file can stay there: the message says so, and you can
remove the file. CamCraft does not use an empty post file: the list of the
posts shows it with a problem, and it cannot be selected or posted.

If the shared library folder is not available (the drive is not
connected), CamCraft names the folder, shows no empty library in its place
and writes nothing there. The machine list then has one row for the
`machines` folder, and the row says that the folder is not available. The
MCP tool `list_posts` says the same in `user_problem`. The same row shows
when the `machines` folder is there but cannot be read, for example when
you have no right to read it, or when the drive goes away while CamCraft
reads the list. CamCraft does not show a part of the list in that case.
One machine file that cannot be read does not hide the others: it has a
row of its own, and the row names the file.

A sync service can make a second copy of a file when two PCs saved the
file at the same time. CamCraft does not list a machine file or a post
file whose name has `conflicted copy` or `.sync-conflict-` in it. Those
are the names that the usual sync services give. A copy with a different
name is listed as a machine or a post of its own. For the same reason
CamCraft does not save a machine or a post under such a name: it says why
and asks for a different name. The fixtures, the cut
recipes and the tool components are one file with a fixed name each, so a
copy of that file is never read. Open the copy yourself to see what the
other PC saved.

The table of options is in `crates/ui/src/cli_options.rs`. The help text and
the option check both read that table.
