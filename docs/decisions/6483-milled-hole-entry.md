## #6483 - Starter holes opened by Bore and Circular

**Decision.** Accept a starter hole from a Bore or Circular cut with a
flat end mill in the same setup. Rotate its moves into the same frame
as the drill moves and the stock before checking a plunge. Count each
angle on the outer circle once, including arcs that cross zero. The
cutter diameter and the complete circle give the opening diameter.
The tool must still clear each side by 0.1 mm. Both the stock under
that disc and the cutter's reach limit the depth.

**Why.** Overlapping arcs can add up to a turn while leaving part of the
rim uncut. A stock grid can also show air at the wrong centre or miss a
narrow ridge. Neither the total sweep nor an empty cell proves the width.
The setup sheet identifies the opening operation and its tool so that a
3 mm pilot enlarged to 9.2 mm is recorded as a 9.2 mm opening. The
LinuxCNC regression reads back the posted moves and checks the stock
before each descent of the 8 mm tool. Checking only the planned moves
would miss a change introduced by posting.

**Alternatives and cost of extension.** A pocket can leave an irregular
opening without a complete circular pass. Supporting it would require
a separate way to establish the centre and width from the swept area
and tests for islands and partial cuts. That part of #6483 remains open.
The existing restrictions on tools that are not centre-cutting remain
in #1449. Changing those requires separate plunge verification.
