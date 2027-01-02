## #9520 - camcraft-sim check: a tool that follows a hole in the T map

**Recommended default, taken unattended** (AGENTS.md "Autonomous Work
Law"). The maintainer can overturn each point below.

- **The T map states the kind of a tool that follows a hole**: `tap`,
  `reamer`, `bore` (a boring bar), `counterbore` and `thread-mill`. These
  are the five kinds that the plunge law names
  (`docs/decisions/7967-nc-plunge-check.md`). One word for all of them, such
  as `hole-tool`, was the other choice. The kinds are the names of the tool
  library, and the note of the report can name the tool. The check reads
  the five kinds in the same way.
- **The entry check reads the centre of such a tool only**, as the NC check
  of the app does for these kinds (`PlungeTool::center_only`). A straight
  feed down is a finding where material stands at the centre of the tool.
  The material at the rim is what the tool cuts. A feed down that is not
  straight and is steeper than a ramp is read at the centre also. The feed
  of a canned cycle (`G84`, `G85`) is read as a `G1` feed is.
- **The depth is not judged against the flute**, and the entry check does
  not ask for `flute=`. The holder law reads `flute=` as before: it gives
  the place of the shank and of the holder.
- **Such a tool has no edge at its centre.** The kind states that, so
  `no-center-cut` is not necessary. `center-cut`, `ball` and `point=` are
  refused with a kind. With one of them, no feed of the tool into solid
  stock is a finding. A tool that cuts at its centre is a mill or a drill
  for the check. `probe` is refused with a kind also: a touch probe cuts
  nothing.
- **`form` (#9577) is refused with a kind.** Neither decision has a rule for a
  form tool that follows a hole. With both words the check would have to pick:
  read the centre only and ask for no flute, as for the kind, or leave the
  material and judge no feed, as for `form`. So the caller states one of the
  two.
- **A note names each such tool that the program uses**, as #7967 decided
  for the app.
- **The stock check does not change.** It cuts the tool as a flat end, or
  with its `corner=`. The kind says how the tool is cut, so the note on the
  tools with no end (#9519) does not name it.
- **The T map has a module of its own**, `check/tmap.rs`. `check/args.rs`
  had no room for the words under the 400-line law. The first commit moves
  the lines, and it changes no behaviour.
- **Not done here:** a sim job cannot state such a tool (#2588).
