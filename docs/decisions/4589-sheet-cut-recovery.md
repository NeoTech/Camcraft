## #4589 - Sheet cut recovery: cut numbers and a partial program

**What was decided.**

- Each torch or jet span is one cut. The plasma and the waterjet post
  write its contour note as `(CUT <n> - C<id> <ROLE> ...)`. `<n>` counts
  from 1 through the whole program, in the order of the stream. The old
  note `(C0 INNER)` was unique only in one operation: a program with two
  operations had two `C0`.
- The partial program is three declared post options: `resumeFrom`,
  `skipCuts` and `confirmSkips`. The post dialog, the MCP `post` tool
  (`post_options`) and the CLI (`--post-option`) already carry declared
  options. No new command, schema field, MCP tool or dialog code is
  necessary.
- The law is one prelude helper, `crates/post/src/post/cut_resume.rs`.
  The two posts call it. The words stay in each post.
- A partial program keeps the whole preamble of the program and of each
  section. A skipped cut writes its note with `- SKIPPED AS ALREADY CUT`
  and no other block: no pierce, no motion, no rapid to its pierce
  point. The program says `(PARTIAL PROGRAM - ...)` after its title.
- A cut that `skipCuts` names, while the contour that encloses it is
  still cut, is refused by name. `confirmSkips` is the explicit
  confirmation. The plasma record states the parent contour, and the
  rule uses it. The waterjet record states no parent, so the rule there
  is: a skipped inner contour and a later outer contour of the same
  operation.
- `resumeFrom` needs no confirmation. The machine cut the earlier
  contours in program order before the failure. This is the usual
  restart, and a second option for each restart adds no safety.
- These are refused by name: a number larger than the number of cuts, a
  malformed option, and a program in which each cut is skipped.

**Why.**

- An operator must identify a contour without doubt before a restart.
  A number that repeats in each operation does not do that.
- A hand-edited program can lose its unit, work offset or torch setup
  lines. The post writes them again from the same source.
- A skipped hole that is not cut through cannot be cut after the outer
  contour frees the part. The post cannot see the sheet, so it asks for
  the statement.

**What was considered and dropped.**

- A restart in the middle of a contour (trim the cut prefix, a new
  lead-in from the scrap side, the kerf and cover laws on the rest).
  This is new geometry in `motion::sheet`, with a resume state on the
  operation, its project-file field, its command and its MCP tool. It is
  not in this PR. The issue stays open for it (`Refs #4589`).
- A block number (`N<n>`) on each cut. The waterjet post writes the
  rapid to the pierce point before the jet-on record arrives. An `N`
  word on the jet-on block would mark a line that opens the jet at the
  wrong place when the control starts there. A safe block number needs
  the number on the rapid, in the two posts. Dropped until a user asks.
- "Part N" as a resume unit (an outer contour with its holes). The cut
  number already names each contour, and a range (`skipCuts`) covers a
  part.
- A `PostOptions` schema field with its own command and MCP tool. The
  declared options give the same function with no new surface.
- A parent word on the `JET ON` record. It changes the CL and `.cnc`
  formats for one refusal. The role rule is more strict and needs no
  format change.
- The laser post. `upstream/main` has no laser post script.

**What it would cost to change later.**

- The note text is in the goldens of the two posts. A change of the
  text moves them again.
- The options are script-declared. A rename changes saved post options
  of user projects that set them.
