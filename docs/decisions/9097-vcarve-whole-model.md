## #9097 - A V-Carve of an engraved part is refused by name

**Decided.** A V-Carve with a whole model (or the stock) as its source
carves inside the section at Top. It is now refused by name when that solid
is not a carving shape:

- it has a flat floor under Top beside the outline (an engraving, or the
  shoulder of a stepped part), or
- it closes a hole of the outline under Top (an engraving with a sloped or
  a round floor).

A model of only the letters carves as before, also with sloped walls and
with the open hole of an O. Picked edges carve as before.

**Why a refusal, and not a carve of the engraving.** The program would have
to guess which floor is the engraving: a part can have pockets, counterbores
and shoulders too. The picks say it. The refusal names the two ways out. The
second one, a model of only the letters, also works on a tilted plane, where
a pick is refused.

**Why the faces, and not sampled planes.** `slice::project` joins 16
sections. A floor thinner than 1/32 of the height of the part is under the
lowest one and reads as air. The rule projects the up-facing faces
(`slice::shadow_above` of the mirrored model), so each floor shows.

**What is refused now and carved before.** Letters that stand on a plate, and
a stepped part: the outline at Top is the finished top of the letters, or of
the step, and the carve cut it away. A model with letters of different
heights is refused too: before, the lower letters were left out with no word.
So is a model of only the letters when the sloped walls of a hole (in an A or
an e) meet above the bottom: its shape is that of an engraving, and the
refusal says that each hole must be open to the bottom.

**Limits.** These are still carved with no message:

- an engraving with no flat floor that runs out through a side of the part,
  or that has a through hole in it;
- a picked top face of an engraved part: the pick says "carve this face", and
  that is also the way to clear the ground round raised letters
  (#9123);
- a plate that has only through holes: it cannot be told from a letter O;
- a floor at the side of the outline that is less than 0.01 mm under Top, and
  each floor less than 0.01 mm wide. A dip that the outline encloses is
  refused at each depth.

**Dropped.** "The section has a hole" as the rule: it refuses the letter O.
A warning in place of the refusal: the cut is on a finished face.

**Stamp.** A path of this kind from before can be the wrong carve. Each
V-Carve without picks reads Stale one time (`stamp_9097`).

**Cost to change.** Small: the rule is one function,
`machining2d::carving_shape`.
