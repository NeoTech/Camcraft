## #3393 - Saved cut recipe actions in the browser

**What was decided.** Save a recipe from its operation's context menu. Open
the saved recipe list from the browser's operation menus. Let the user
choose the current geometry pick or stock when applying a recipe. Show a
confirmation when the library reports that the name already exists.

**Why.** The browser already exposes operation actions and identifies the
active setup. The existing library owns name handling and persistence.
`ApplyCutRecipe` owns validation and operation creation, so the UI shares the
command's refusal text and one-step undo.

**Considered.** A separate library window would add another place to manage
operations and another path to reach the same commands. Moving the entry
point later would require changing the browser actions and their tests.
