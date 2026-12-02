## #4721 - FANUC G80 in the canned-cycle group

**Chosen:** a new `Dialect` flag, `g80_in_cycle_group`. When it is true,
the block decoder does not put `G80` in group 1. It sets a separate
`cycle_cancel` flag on the block. At the start of the motion step, this
flag stops the cycle (the sticky R, Z, Q and P values and the G98 initial
level are cleared) and sets the motion mode back to the mode from before
the cycle. The interpreter records that mode when a cycle code starts a
series. Then the block runs as a usual block: a group 01 code on the block
(`G0`, `G1`, `G2`, `G3`) sets the mode, and the axis words move in that
mode. If there is no mode from before the cycle, axis words on the `G80`
block are refused ("no active motion mode"), as on any other block.

`G0 X5. G80` and `G80 G0 X5.` give the same result, because the two codes
are in different slots of the decoded block. `G80 G18` is permitted on one
block, because the cycle stops on that block. A cycle code after `G80`
starts a new series and must give R and Z again.

**Dialects:** only `Dialect::fanuc()` sets the flag. Our source is the
FANUC milling G-code table (group 01 for `G0`..`G3`, group 09 for the
canned cycles and `G80`) and its canned-cycle chapter (`G80` or a group 01
code cancels the cycle). `rs274()` keeps the RS-274/NGC rule (NISTIR 6556:
`G80` is in the motion group, and axis words on its block are an error).
`tormach()` is a LinuxCNC-based control and keeps the NGC rule. `grblhal()`,
`tinyg()` and `carvera()` put `G80` in the motion group as NGC does, by
general knowledge of these controls. `haas()` is a FANUC-style control and
probably follows the FANUC table, but this change used no Haas source for
the `G80` block. A caller can set the flag on any dialect; a later issue
with a Haas source can set it in `haas()` with one line.

**Why:** the change stays in the dialect path. The NGC path, its error
messages and its line numbers do not change. The `Group1G::Cancel` variant
stays for the NGC dialect. The FANUC path does not model group 09 as a
full second modal group: a cycle code still sets the motion mode (as
before), and only `G80` is moved out of group 1. That is enough for the
FANUC behaviour of `G80` and keeps the cycle code unchanged.

**Considered and dropped:**
- A full group 09 model (motion mode and cycle mode as two fields). It
  touches all cycle paths and `ModalState.motion`, a public field. The
  smaller change gives the same moves for the programs of the issue.
- A choice by dialect name (`name == "fanuc"`). A flag is explicit, and a
  caller can set it on a custom dialect.

**Open:** `G0 G81` on one block stays refused in all dialects (two codes
in the group 1 slot). On FANUC, the codes are in different groups; the
behaviour of that block is not in the source used here.

**Cost to change later:** low. The flag is one field of `Dialect` with a
default of false. A full group 09 model can replace `cycle_cancel` and
`motion_before_cycle` without a change to the tests of this issue.

**Coverage:** `crates/gcode/tests/parse/fanuc_g80.rs`. Before the fix,
four of its six tests failed on `4dc4ce6cf` ("multiple G-codes from
Group 1 (motion) on one block" and "axis coordinates are invalid on a G80
cancel block"); the NGC refusal test and the no-mode refusal test passed.
The `G80 G18` check was added after the fix.
