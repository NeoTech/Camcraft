## #4688 - The headless MCP server saves a post script only after an opt-in

**What was decided.**
- A new field `Env::post_save` controls `save_post_script`. It is off by
  default (`Env::fresh`).
- The headless MCP server sets it only when its person starts it with
  `camcraft-cli mcp --allow-post-save` (`Server::allow_post_save`).
- Without the opt-in, `save_post_script` is refused by name. The refusal
  names the flag. No file is written.
- The live app session sets the field. Its approval gate already asks the
  user before each `save_post_script` call (`GateKind::FileWrite`).
- `select_post` stays without an opt-in.

**Why.** A post script decides the G-code that CamCraft writes. The post
gate judges the toolpaths. It does not judge the text that a custom script
writes. The person who starts the server must agree before an agent can
write such a script.

`select_post` writes no file. It can only select a built-in post or a
`.cps` file that already exists, and the file must load and run. Without
the opt-in, an agent cannot put a new script in the user posts folder
through MCP. Thus a selected user script is a file that the person put
there, or that a session with the opt-in saved. A gate on `select_post`
would also block the selection of the built-in posts, which are reviewed
code.

**Dropped.**
- An environment variable as the opt-in: a flag is visible in the command
  line of the client configuration, and an inherited variable is not.
- Opt-in for `select_post` of a user `.cps` path: see "Why".
- A separate opt-in for job scripts. A script that calls
  `cam.call("save_post_script", ...)` uses `Env::fresh` and is refused too.
  No script needed this. A script flag can come later if a user asks.

**Cost to change later.** Small. The field is one bool. A different opt-in
(a config file, a second flag for `select_post`) sets the same field.
