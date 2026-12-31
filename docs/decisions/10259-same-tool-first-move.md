## #10259 - Centroid mill: the first move of a section with the same tool

**What was decided.**

- **Lift to the clearance height, not to machine home.** A section with no
  tool change starts where the section before stopped. Its first move goes up
  to its clearance height (else its retract height), then across. It never
  goes down first.
- **A feed or an arc goes to its stated start first,** by rapids, when that
  start is elsewhere in X Y or higher than the tool. This is the order the
  post uses after a tool change. When the start is under the lift, the way
  down to it is a rapid too.
- **A canned cycle** is reached at the higher of that height and its R. With
  G98 the tool goes up there also over the same X Y, because G98 returns to
  the height the cycle starts from.
- **With no height stated,** a first feed or arc whose start is elsewhere in
  X Y is refused by name: a rapid across would run at an unproved height. A
  first rapid and a first canned cycle keep the text they had.

**Why.** The tool can stand under the top of the stock where the section
before stopped, and X Y from there goes through it.

**What was considered and dropped.** A lift to machine home: it needs a move
in machine coordinates in each such section and changes programs that are
right. The feed from where the tool stands: it cuts a line the path does not
hold.

**What it would cost to change later.** Small: one post and its tests.
