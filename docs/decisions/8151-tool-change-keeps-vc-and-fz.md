## #8151 - The speed and the feeds of an operation: down by themselves, up by hand

**What was decided** (owner, 23 to 27 Dec):

1. **Outside of the open page no number of an existing operation goes up by itself**,
   whoever gave it: speed, cutting feed, plunge feed and each other feed. An edit
   of a tool or a row, another material, another tool by a command, a move, a paste, another
   machine, Generate, a file that opens and an edit of something else give the lower of two
   numbers: the one of the rule and the one that stands.
2. Up only by a number that is stated in that very call (that number, and nothing else rises
   with it), by "Apply suggestion", or by Undo. Where the tool gives more, the page says it,
   and an agent gets the same words (`kept`).
3. So no mark of a number decides a rise there. The marks (typed, or the tool's,
   `8143-typed-numbers-are-remembered.md`) say how far a number goes down, what the page
   says, and what follows on the open page.
4. **On the open page** the user sees each result before he applies it. The numbers that he
   did not type follow the tool on the page and the speed that he typed, up and down. A typed
   speed keeps its surface speed and a typed feed its feed per tooth (per revolution for a
   drill), and none goes over what was typed.
5. Tools can be tried on the page. Each try is worked out from the operation as it is stored,
   what was typed on the page, and the document of now (tools, rows, machine). Nothing of an
   earlier try is kept. When something else gives the operation other numbers, the tries are
   over and those numbers stand.
6. "Apply suggestion" states the speed and the feed: in the row of the tool, or typed where
   the operation has its own speed.
7. Another machine changes no number and stales no path (#1241): the post names what is over
   its limits. Generate takes the numbers that stand.
8. A tool states a speed and a feed per tooth: where its speed alone is given, its feed
   follows, up and down. A speed and a feed that are given together are one pair. It is held
   as a pair to the machine of each setup that runs it. Where an edit leaves the feed as it was
   ("Hold feed"), the feed stands, and never at more for each tooth than the tool had.
9. A Drill and a Thread get at most what their tool states: the post refuses more.
10. The maximum chip load that a tool states (#6137) holds each feed that the program gives.
   A typed feed over it stays, and the post names it: a warning, and a refusal over two times
   the maximum. A tool that states a maximum and no number of teeth cannot be judged: it gives
   no feed above the start value of the kind. Only a lathe tool is exempt, by its kind. A tap
   is judged by the feed that it runs, its pitch at each turn, also where the cycle is Auto.

**Limits are ceilings.** The number that stands, the machine, what the tool of a Drill or a
Thread states, and for a feed that was typed on another tool the chip table and the maximum
chip load: over one of these two the own feed per tooth of the tool counts.

**Where:** `app/src/operation/landing.rs`. `at` works the numbers out. `follow` is `at` with
no number above the one that stands, for everything outside of the page; the command history
asks it for each operation beside which a command changed something
(`app/src/commands/follow.rs`), so a new command cannot go round it. The page:
`app/src/tool_change/page.rs`. In the user interface the parameters and the speed of the draft
have no other setters than those of `ui/src/op_draft_typed.rs`, which take who gives the
number. The compiler refuses another way.

**Taken unattended, inside those rules:**
- An operation that runs the speed of its tool gets that speed as its own where a change that
  states no speed would raise it: another material, a row that goes, another tool, a copy in
  another setup. The smallest example: a tool with S5800 and a steel row of S1500, a pocket in
  steel, and then the material of the stock is cleared. The pocket runs S1500 as before, now as
  its own speed, and the page says that the tool gives 5800. The file marks it as a speed of the
  tool: a slower tool ends it (the tool edited to S1000: the pocket runs S1000 and has no speed
  of its own), and "Apply suggestion" writes the row of the tool, which the pocket then runs.
- The speed that an edit states for a tool or a row reaches the operations that run it. Their
  feeds do not go up with it.
- "Clear" of the operation's own speed, and `spindle_rpm: null`, state the speed of the tool.
- A tapping cycle and a lathe operation run the speed of their tool and take none of their own
  (#5172), so another material can raise it, as before. The feed of a tap is its pitch times the
  speed that really runs.
- The steps are no matter of this rule: one that nobody typed follows the tool and the material,
  a typed one stays.
- A typed number lands as it is typed, also over a limit, and the post names it, as before.
- Under 1 mm/min nothing is made up: the edit of a tool is refused, also a speed alone, and
  the post names the operation.
- A machine that does not run an operation (a lathe under a pocket) gives it no limit.
- A tool that is held to the machine (#6878) keeps its feed per tooth, by the function that a
  tool from the catalog has (#6537, `held_feed`).
- The other feeds that an operation states (ramp, entry plunge, finish, boundary) follow the
  rule of a typed feed. Retract and "Auto" feeds do not move.
- A tool without a stated number of flutes: the feed per revolution stays.
- The typed stepover of a Face is a share of the cutter and keeps that share on the page.
- Each number of a cut recipe counts as typed: somebody saved it.

**In the file:** nothing beside the marks of #8143. An older build posts the same numbers.

**Why:** the same rpm on another diameter is another cut, and the same mm/min with half the
flutes is twice the chip. A feed that goes up where nobody looks breaks a tool, and each rule
for a rise that asked who had typed a number had one door where the answer was wrong.

**The catalog:** thirteen shipped milling cutters stated more than the top of
our own chip table for aluminium, four of them more than the post accepts there.
They state the top of the table now (`assets/tools/SOURCES.md`). Thus a new
operation with a shipped tool is not refused for its feed in any material.

**Dropped:** to store what a typed number means (surface speed, feed per tooth, a ceiling)
beside the number; a cache of the tries; a rise outside of the page for a number that nobody
typed. Each needed a mark that is always right.

**Cost to change later:** one function, with its tables in `app/tests/never_up.rs`,
`app/tests/tool_change.rs` and `app/tests/number_doors.rs`.

**A typed feed over the feed per tooth of the tool:** the number stays, and the
page says it beside the cutting data: "0.076 mm/tooth, EM-0600-4FL states 0.047".
It is a note: it changes no number and stops nothing, and it also speaks where no
material is stated. A tool without a feed or a speed gives no note.
