## #9884, #9696 - a new milling operation runs at most the feed of its tool

**Decided.** A new milling operation for which nobody gives a feed takes the rule that a face to size
has since #9636. It stores the numbers that a new operation always stored, 1200 and 300, with the mark
that nobody gave them. What runs is the lower one of the stored feed and the feed of the tool for the
material in force: the row of the material, else the feed of the tool. The plunge feed is at most a
quarter of that. It is worked out each time the operation is read, so a later tool or a later material
needs no new start value (#9696), and nothing runs faster than before.

- **Only a row that names the material gives more than 1200**, as before. Such a row leaves its number
  stored. A tool without a row gives 1200 at most then, also when it states no feed. A Face stays as
  #9636 has it and runs the stored number there. A Slot Undercut stores no row, so it runs 1200 at most.
- **Which kinds:** each milling kind with a cutting and a plunge feed, Slot Undercut too. Not a Drill and
  a Thread, which have a rule of their own (#2598), and not the turning kinds (#9631).
- **Which doors:** the window with its own ways (ribbon, "machine this pocket", guided setup, sheet
  job), `add_operation`, a pocket of `detect_pockets`, a quick op and the Bore of a hole pattern. A feed
  that the caller names is given, each one alone. A test names each place that makes an operation. A
  paste, a duplicate and a recipe take the marks of their operation along. An operation of a saved
  project has none and stays as it is.
- **The operation graph** hands over all parameters as they run. It says which port the user edited, so
  that feed is given, also with the number that stood there, and no other one. For a Face it stays as
  #9636 has it.
- **A tool with no feed that can be used** (none, zero, no number, or under 10 mm/min) holds nothing: the
  start values run, and the operation says it. It uses the chip load warning (`chip_pair`), as #9631 does
  for an insert, so the gate, each post, the operation row and MCP show it. It is a note and never
  refuses. The limit of 10 is there because the helix entry of a pocket can take a tenth of the cutting
  feed, and a post in inches writes less than F0.005 as F0. A Face has no such entry and keeps the rule
  of #9636, which holds it to at least 1.
- **A speed that the machine holds** (#7569): the edit of a tool is judged at the stored feed of each new
  operation, 1200, as before. A tool can have more than one operation, and an edit that goes in changes
  all of them, so a lower feed of one frees no edit here. A Face is judged as it runs (#9636); a plunge
  feed over the limit that the user gave keeps the refusal that its stored feed had.
- **A check that reads one feed** of the operation (the spindle power) reads the highest feed that cuts:
  a ramp feed or a finish feed that the user gave can be over the feed of the tool. It never reads more
  than the stored feed.
- **Another kind** keeps the marks where it can have them. A pocket that becomes a contour stays at the
  feed of its tool. Before this, a face to size lost its marks there.
- **Files.** An older build reads a mark on a Face only: it would run the stored F1200. So a project
  with a mark on another kind has version 116, and a library with such a recipe version 4. An older
  build refuses both by the version. A file without such a mark keeps the version that it had. A mark
  that somebody puts in a file of an older version is not taken, and the open says it (for a recipe
  library: a line in the log).

**Why.** Each new operation started with F1200 and a plunge feed of F300, with each tool that has no row
for the material. A tool that states F600 cut at twice its feed, and nothing said it.

**Dropped.** The feed of the tool as a new stored start value: each door, each later tool and each later
material then needs its own rule, and one that has none keeps the feed of before. A feed above 1200 from
a faster tool: it can make a job faster that nobody looked at. The user can type it.

**Cost to change later.** The rule is in `open_feeds.rs`; the stored numbers need no change.
