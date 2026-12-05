## #5421 - Grbl-family posts: `!` and `~` never reach a comment

**What was decided.** `clean()` in `grbl.cps`, `grblhal.cps`, `fluidnc.cps`
and `carvera.cps` replaces `!` and `~` with a space, as it already does for
`( ) % ;`. Each name that these posts write in a comment goes through
`clean()`: the title (the machine's name), the optional machine, post and
tool-list lines, the setup, operation and tool names, and the name of the
next setup at a setup change. A program note goes through the prelude's
`commentText()`, which removed both characters before this change. No other
comment of these four posts holds user or stream text.

**Why.** Grbl reads `!` (feed hold) and `~` (cycle start / resume) as
real-time commands. It takes them out of the serial stream at each position,
also inside a `( )` comment (Grbl v1.1 wiki, "Commands", real-time
commands). A setup named `Rough!` can thus hold the feed in the middle of a
program, and a `~` can end a hold that the operator has set.

**A space, not a removal.** The other delimiters become a space, and runs of
spaces are folded to one. `Rough!~pass` thus posts as `Rough pass`, not as
`Roughpass`, and two words that the character separated stay two words.
`tinyg.cps` does the same for its own set.

**Considered and dropped.**

- A shared cleaner in the prelude for the names. Dropped: each post keeps
  its own `clean()` with its own character set (TinyG also removes
  `/ { } $`), and one regular expression in each of four files is the
  smallest change. Output without `!` or `~` is byte-identical, so no golden
  changes.
- `?`, the third printable real-time character of Grbl (status report).
  Not changed here: the issue names `!` and `~`, a status report moves
  nothing, and both `clean()` and `commentText()` write `?` in place of a
  character that is not printable ASCII. A change of that replacement
  character changes the output of each post that uses it. It needs its own
  issue.
- The other posts with the same `clean()` shape (Mach3, Mach4, LinuxCNC,
  Tormach and the rest). Not changed: their controls were not checked for
  real-time characters, and this issue is about the Grbl family.
- Carvera's control was not checked against its own documentation for `!`
  and `~`. The post gets the same change because the issue names it with
  the Grbl family, and the change removes text only from comments.

**Cost to change later.** One character class in each of the four posts,
and the pin `grbl_family_comments_hold_no_real_time_character`
(`crates/post/tests/script_dialects/comment_escape.rs`).
