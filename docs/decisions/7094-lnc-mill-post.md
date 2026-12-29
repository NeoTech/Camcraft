## #7094 - LNC Mill: a 3-axis and 4-axis post for LNC milling controls, drafted

The sources are the maker's own manuals, cited by page in the header of
`assets/posts/lnc-mill.cps`, and programs that a user has run on a Syil X7
with an LNC control and an A table ("the programs" below). The programs were
read for the words they hold; the post that wrote them was not used. No vendor `.cps` was read or copied. No LNC
control has run this post's own output yet, so the state is **drafted**.

**Decided.**

1. **A new script, a variant of `fanuc.cps`.** The control reads most
   Fanuc words, but the differences below change motion, so an option on
   the Fanuc post would put them on every Fanuc user's settings page.
2. **G43 comes on again in every section, and the safe retract is G53.**
   A machine file that states no safe Z gets G28. G28, G30 and G53 cancel the
   length offset on this control (2016 manual, p. 50). A section that keeps
   its tool would otherwise rapid down with no offset.
3. **X/Y first at the retract height, then `G00 G43 H.. Z..` straight
   down.** This is the order of the manual's examples and of the programs, and the
   traverse passes above the work holding. Nothing moves Z between M06 and
   X/Y: the programs have no such block. A machine whose tool change macro
   leaves Z low would need one. The app still judges the first traverse at
   the clearance height, which is the stricter reading (`traverseAtAxisTop`
   stays undeclared).
4. **A rapid never moves Z together with X or Y.** G00 axes move
   independently, so a diagonal rapid does not follow the line.
5. **A full circle is two half circles, and each arc is checked.** The
   manuals show no full-circle block, and the control alarms on an arc whose
   end is off its circle. The post refuses above 0.005 mm as written, or above
   the `controller.arc_tolerance` that the machine file states.
6. **Tapping is `G84` alone**, as in the programs. The manual's examples put
   it between `M29 S..` and `M28`; the option `rigidTapM29` writes that, and
   peck tapping needs it.
7. **H and D are the tool number, tools 1 to 99.** D stops at 99.
8. **An O word only when the document states a number, 1 to 8999.** The
   control names a program by its file and keeps O9000 and up for macros.
9. **`parkXY`**, an optional end position in machine millimetres, written
   with G53 and checked against the machine's travel.
10. **The A axis turns the part, after `haas.cps`** (#1984, #5191). With Z up:
    `M11`, `G00 A..`, `M10`, then coolant and X/Y. An upright section states
    A0 and the program ends at A0. The machine file states the sense of A.
11. **A setup that turns the part is asked about** (`turnedSetups`): the A
    axis turns it, or it is clamped again by hand. Drilling, tapping and arcs
    at an angle need such a setup; a tilted operation is straight moves only.
12. **A cut that turns A is G93**, one F in every block, with the clamp off
    for the whole operation. No block turns 180 degrees or more, because the
    control can take A the short way (a parameter).
13. **High speed mode is `G05 P1` to `P5` and `G05 P0`**, off by default. AM
    names the word as `G05 R1` to `R10`; the control in the programs reads P.
    What a level does is set at the control, so the post states no accuracy.
    It is not written for drilling, tapping or a cut that turns A.
14. **Refused by name:** probing, a B or C tilt, G68, fine boring,
    left-hand taps, a dwell on a cycle that has none here, and an extended
    work offset that the machine file does not state.

**Dropped.** G05.1, G43.4 and #5061 from the Fanuc post: the manuals do not
have them.
G76: its shift direction is a machine parameter.

**Not settled by the manuals, to check on a control.** The 2016 manual lists
G21 but not G20, and says that writing G21 can raise alert 510211, so an inch program is the least
certain output. It carries a note to set the control to inch first. The alert
is a reminder that a switch of units needs a reset (maintenance manual). The sense of A depends on how the table is mounted. `(...)` comments need comment type 1. M codes other than
M00, M01, M02, M30, M98 and M99 belong to the machine builder.

**Cost to change.** Each item is one function in the script and its goldens
in `crates/post/tests/recorded/golden/lnc-mill` and
`crates/app/tests/golden/nc/lnc-mill`.
