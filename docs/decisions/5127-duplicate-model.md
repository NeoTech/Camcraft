## #5127 - Duplicate an ordinary model

**What was decided**

- A duplicate is a normal model entity. It shares immutable facet `Arc`
  storage, starts at revision 1, and gets a new fidelity vouch at revision 1
  only when the source vouch is live.
- Automatic names use the existing bounded numeric rule. A trailing numeric
  suffix is replaced, so `Part (2)` goes to the next free `Part (n)`.
  A stated MCP name uses the ordinary reserved-name and free-name checks.
- A linked file update matches every model by the resolved path and executes
  every validated `UpdateModel` in one `BatchCommand`. Each model keeps its
  own stored link text and transform.
- An import with no stated model name, or with the name of a model linked to
  that path, uses the all-linked path. A stated new name still creates a new
  model, which preserves the existing MCP import behavior.
- A hidden or grouped source creates a visible, ungrouped copy. Fixture,
  stock, operation, visibility, selection, pick and generated-path state is
  not copied.

**Why**

The command must be a complete, independent document row while it avoids a
second mesh allocation. Revision-scoped source faces and solid ranges must
be landed against revision 1, and a stale vouch must not become authoritative.
The linked-file rule has to share one parsed mesh and one undo entry across
the GUI, link watcher, script host and MCP.

**What was considered and dropped**

Re-importing the source or copying every component was dropped because those
paths also copy fixture, group or CAM identity. One import entry per linked
model was dropped because one Undo would restore only part of the file
change. Treating every explicit import name as a linked update was dropped
because MCP currently uses a new stated name to import another model from
the same file.

**Cost to change later**

A project-level instance schema would replace the ordinary model rows and
needs a format decision, migration and operation-reference changes. A
transactional apply helper would change the `Command` trait and every caller.
Today each linked update is validated before the infallible batch apply.
