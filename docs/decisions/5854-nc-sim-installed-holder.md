## #5854 - The external NC simulation judges the installed holder and neck

**Decided.** `nc_sim::map_tools` resolves, with each mapped tool, the
installed assembly the CAM post gate reads: the body's holder bands, the
drawn neck, and the tool as `tool_body::judged` returns it. A document tool
(explicit map or document number) reads the body and drawn cutter on its
entity. A library row reads the body and drawn cutter that its file carries.
`checks::verify_sections` builds the stack as `fixture_struck::op_hits` does
(`shank_with_body`, `stack(...).with_neck`). A tool with no body and no neck
is the plain holder cylinder as before. The selection order (explicit map,
document number, library row; a library row before a document tool of the
same name in an explicit map) is unchanged.

**Why.** CAM verification finds a collar strike that a single cylinder misses
(#368). The NC library built `HolderStack::cylinder` from the base tool, so
the same tool, moves and clamp passed there. A body that no longer fits its
tool refuses that `T` number by name, as the post gate does.

**Dropped.** (1) Resolving the body only for document tools: a library row
can carry a body (#889), so the mapping would stay half-installed. (2) A new
`NcSimOptions` switch: the installed assembly is the truth, not a mode. (3)
The target-model body laws (`ShankHit`/`HolderHit`) still read the stored
cylinder; the issue names the fixture check. Filed as an open point.

**Stamp.** The NC simulation is a pure read of the document: no stored
verdict, no cache key. No stamp salt moves.

**Change later.** Remove `NcTool::installed`; every NC fixture verdict goes
back to the cylinder (unsafe).
