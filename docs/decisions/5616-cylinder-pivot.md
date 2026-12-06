## #5616 - Scope the cylinder alignment pivot to the picked model

**What was decided:** Use the world-space bounds centre of the model named
by the cylinder pick as the rotation pivot. Resolve the same model entity
that supplies the picked cylinder axis. Require finite, ordered bounds and
calculate each midpoint as half the minimum plus half the maximum. Keep
the existing composition with the held alignment and its final finite
result check. The shared undoable command serves both the GUI and MCP.

**Why:** Importing an unrelated model must not move a setup's machining
frame. The previous centre included every imported nonfixture model.
The selected model's bounds include its placement once and give the pivot
a scope that matches the user's pick. Half-before-sum midpoint arithmetic
avoids an unnecessary overflow for large finite bounds.

**Considered and dropped:** Keeping the global bounds preserves the defect.
A point on the cylinder axis would also exclude unrelated models, but it
changes the pivot convention more broadly. Reworking geometry validation
throughout the model APIs is separate work; this change checks the bounds
used by cylinder alignment.

**Cost to change later:** Another pivot convention would change the
alignment calculation and its regression tests. The command and project
format need no new fields. Computing bounds for one model replaces the
previous traversal of all imported models.
