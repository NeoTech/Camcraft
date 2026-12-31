## #10240 - 2D Contour finish at final depth

**What was decided:** Keep the option in the existing Contour finish record
as `at_final_depth`. It defaults off, and its UI checkbox is visible but
disabled while the finish sequence is off. The rough band still uses the
configured depth ladder. Finishing and spring bands keep each ring's deepest
legal level, including a geometry floor; open runs cut at effective Bottom Z.

**Why:** The option changes only finishing and spring bands. The existing
record, project DTO, MCP merge patch, undo and digest already carry it without
a second operation field. An opt-in project version protects older readers
from silently dropping it. The cutter flute and rough sweep guards refuse
unsafe full-depth work by name. The rough sweep is read at each finishing
ring's Z: upper rough XY cannot stand in for a deeper narrow feature. Empty
rough cover also refuses an active finishing ring. The whole-model and stock
first plan already reads a complete, proven prior stock top; the review pin
holds that behavior for a preceding Face. The final-depth hint is hover help
only while the finish sequence is on.

**Considered and dropped:** Changing the operation's Bottom Z would lose
geometry floors and stock; changing the rough stepdown would alter roughing.
A silent stepdown fallback would hide unsafe material. Other operation kinds
and the V2 finish refusal stay unchanged.

**Cost to change later:** The option is a nested project/MCP key and has a
conditional version barrier; a later change must preserve the existing key
and old files.
