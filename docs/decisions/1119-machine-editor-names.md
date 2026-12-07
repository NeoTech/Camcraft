# 1119 - machine editor window: names are guarded by a sweep

- Chosen: add a sweep test over the machine editor window and the file editor, and make the shared `unnamed_inputs` helper check check boxes too.
- Why: the stacked PR #5379 puts the machine pages on the form seam, and the seam already names every input. The sweep shows no unnamed input is left, so no widget code changes. The sweep keeps it so.
- Dropped: a second naming mechanism (the form seam is the one mechanism); a code change with no failing input to fix.
- Not covered here: the tool library list, the tool shape window, the `tests.rs` scaffold text box and the dock splitters stay open on #1119.

## Folded slices (coordinator order, 4 Dec)

- Tool library: a sweep (`the_tool_library_names_every_input_with_a_stack_and_on_the_holders_page`) runs the name census over the tool page with a built stack and the Holders page. It finds no unnamed input on this base, so no widget change.
- `tests.rs` scaffold text box: already named "Scratch" through `fields::named` (`tests.rs`, line 504). Nothing to change.
- Dock splitters: the census (`name_census.rs`) lists them but does not fail on them; they belong to the dock, not to #1119 (#658). Left as they are.
- Tool shape window: stays on the branches of sn3ro (`issue/1119-tool-shape-names`).
