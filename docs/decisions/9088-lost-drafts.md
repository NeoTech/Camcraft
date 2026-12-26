## #9088 - The tool library names a lost body and an emptied stack

**Decided:** the editor's body draft records the draft mesh of its last
Apply and the facets that the Apply made. The status line names the body
only when the body that takes the draft's place is not that one. The "no
machine" line of the Machine page says "travel and fixture checks cannot
run", with the words of the Issues card.

**Why:** after an Apply the draft still holds the imported mesh until the
next draw, so a comparison with the old body alone would report a loss after
each Apply. The collision check does not need the machine.

**Dropped:** a flag without the draft mesh (an undo, a new import and a redo
would leave the new import unnamed); a comparison of source names (two files
can have one name).

**Cost to change:** small; view state and status text only, nothing is saved.
