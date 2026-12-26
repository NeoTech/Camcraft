## #9148 - The shank, holder and rapids of a sketch mark are read on the stock that the earlier operations left

**Decided:** The mark law of a sketch (`mark_law::mark_surface_into`) hands its stack findings to the same reread as its depth findings (#7112). `verify::acquit_mark_stack_by_prior` drops a shank or holder finding when each band of the tool stands over the highest column under its own disc, along the whole move. It drops a rapid finding when the cutting edge clears too. On a straight lift out of the cut before it, the edge starts in the kerf that the depth law judged, so there the top of the flutes must clear.

**Why:** The depth half of the law read the faced top, and the other half read the raw block. A short-fluted cutter under a wide shank was refused in each faced top, although nothing stood there.

**Safe side:** The reread uses the sure grid: a column is lowered only where an earlier operation surely cut the whole cell. A posed move, an unreadable height or no sure grid keeps the finding. A mark on a part keeps its law, with no reread.

**Considered and dropped:**

- Judge the stack against the mesh of the stock as it stands: the sure grid is the reading that the other laws of the operation already share.

**Stamp:** No salt. A saved mark keeps its findings until it is generated again. That holds a post that could go; it never lets one go that must not.

**Cost to change later:** One function in the sim crate and one call. No parameter, stored field or project format changes.
