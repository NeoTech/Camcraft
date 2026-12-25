## #8812 - The 2D Contour lead lists use the rotary lead words

**Decided:** The Lead in/out list and the Lead out list of a 2D Contour show Tangent line, Tangent arc and Half circle where they showed Linear, Arc and Tangential. The folded Leads summary and the compensation note that names the Linear lead use the same words. So do the refusal and note texts that name these leads (compensation "does not ride a Tangent line lead-in", the V2 "cannot enter by the Tangent line lead", "choose the Perpendicular, Tangent arc or Half circle lead", "set a Tangent line or Tangent arc lead-in", the open-contour "Tangent arc lead-in" note), and the 2D guide (`operations-2d.md`).

- Only text changes. `Lead::Linear`, `Lead::Arc`, `Lead::Tangential` and the stored tags (`linear`, `arc`, `tangential`) stay, so a saved project loads and posts as before.
- The order of the list stays, so the stored index of a pick does not move.
- The tests read the labels, the folded Leads summary and the three stored tags, and the refusal tests pin the new words.
- The rotary and multi-axis "Tangential" lead, the Arc entry and the laser/waterjet Arc/Straight keep their words.

**Why:** #8079 rule 6 asks for one set of words for the same shapes in the rotary and the 2D lead lists.

**Considered and dropped:** renaming the enum variants or the stored tags: it needs a project migration and gains nothing for the user. The laser and waterjet lists (Arc, Straight) name other shapes and stay.

**Cost to change later:** Three strings in each of two lists and one summary.
