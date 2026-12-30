## #9537 - WinCNC plasma post and the ShopSabre SideKick 10 (drafted)

**What was decided.** CamCraft ships the post `wincnc-plasma.cps` ("WinCNC
Plasma") and the machine file `shopsabre-sidekick-10.mch` ("ShopSabre
SideKick 10"). The state is **drafted**: no user has run a program on a
control. The post writes X and Y motion only. Each torch command is a
setting that the user confirms, and an unset one refuses the program.

**Sources.** Only the makers' public manuals and one public catalog. The
author has not seen a vendor post for this control. The user of the table
says on the issue: inch units, WinCNC 3.1r9, and no manual found for this
table. The newest public manual is for 3.1r5, so a change between 3.1r5 and
3.1r9 is not known here. Later the user gave the settings file of the
control (`WINCNC.INI`), a picture of its main screen and the macro files
that its `CNC.MAC` calls. They are private: they and their values are not in
the repository.

| Short name | Document |
|---|---|
| 3.1 | WinCNC Controller User's Guide 3.1r5 |
| 3.0, 2.6, 2.5 | The same guide, 3.0r14, 2.6r5 and 2.5r1 |
| Techno | Techno CNC, WinCNC Plasma User Manual, 2021 |
| Catalog | ShopSabre plasma catalog, updated 3-24-20, SideKick page |

**Each word that the post writes** (the printed page):

| Word | Meaning | Page |
|---|---|---|
| `G20` | inch | 3.1 p138, 3.0 p145, 2.6 p93, 2.5 p77, Techno p23 |
| `G22` | millimetre | the same pages |
| `G90` | absolute | 3.1 p142, Techno p23 |
| `G40` | cutter compensation off | 3.1 p139, 3.0 p145, 2.6 p94, 2.5 p78 |
| `G0 X Y` | rapid | 3.1 p136, Techno p23 |
| `G1 X Y F` | cut; `F` is in units a minute and is the last word | 3.1 p131, p136 |
| `G2` / `G3 X Y I J F` | arc; `I` `J` are from the start in G90 and G91 | 3.1 p136-137, p142; 2.5 p76, p80 |
| `G4 X` | dwell in seconds | 3.1 p137, 2.5 p77 |
| `[ ]` | comment | 3.1 p131, 2.5 p73 |
| `L38`, `L39` | torch on, torch off (only if the user sets them) | 3.1 p152, 3.0 p157, 2.6 p103, 2.5 p86 |
| `M` and a number | the table's own macro (only if the user sets it) | 3.1 p54, p112; 3.0 p54 |

**Each word that the post does not write, and why:**

| Word | Why | Page |
|---|---|---|
| `G21` | it is **centimetre** in WinCNC | 3.1 p138, Techno p23 |
| `G54` to `G57` | they select a head and can move it to the current X Y | 3.1 p140, 2.5 p79 |
| `G91.1` | no manual has it; `I` `J` are always from the start | 3.1 p142 |
| `G41`, `G42` | "should be used only for bit wear compensation" | 3.1 p139 |
| `M2`, `M30` | not commands of WinCNC; they are there only as macros | 3.1 p112, p165-168 |
| `L36`, `L37` | height control on and off: no manual gives their place in relation to the torch command | 3.1 p152, Techno p23 |
| `L38 T# P# D# C#` | slow start, THC active delay and cut height delay: a program can set them, but the saved THC configuration has them already, and no manual says which one wins | 3.1 p56, p152 |
| volts, pierce height, cutting height, the material | no manual gives a program command that sets or selects them; they come from the saved THC configuration | 3.1 p54-56, p152-153 |
| a bare `G4` | it stops until the operator pushes ENTER | 3.1 p137 |
| two commands on a line | "Error - Multiple Commands" | 3.1 p114 |
| `{ }` `~` `%` `#` in a comment | variable, built-in command, characters that a control can skip on | 3.1 p131, p112, p90 |

**Decisions, and why.**

- **The torch commands are options with no default.** 3.1 p54: "Plasma
  torch height operation uses macros that are defined in WinCNC", normally
  called with user-defined M codes (M61 - M66). The maker of the table
  writes them in its `CNC.MAC` file. No public manual gives those of
  ShopSabre. A guess can fire the torch at a wrong height, so the post
  refuses until the user states: torch on, torch off, and who does the
  touch-off, the height control, the raise after a cut and the pierce delay.
- **Who touches the plate is a setting of its own** (`touchOffBy`). A user of
  such a table confirms that its torch on macro does the touch-off itself.
  With both macros in the options, the program wrote both, and the table
  would touch the plate two times at each pierce. A different table can have
  a torch on macro that only fires. Thus the user states which one it is. The
  post refuses three cases: nothing is stated; the torch on macro does it and
  a touch-off command is also given; the program does it and no command is
  given. Dropped: `none` in the touch-off option as the only sign, because
  nothing told the user to look into the torch on macro. Dropped: a fixed
  rule for one table.
- **`L38` needs a touch-off macro.** It is torch on only, and with no touch
  "the torch fires from whatever height it is at" (3.1 p56).
- **A dry run is what the torch on macro makes of it.** A user of such a
  table confirms this for theirs: the macro still touches the plate and goes
  to the pierce height. It leaves out the arc, the pierce delay, the move to
  the cutting height and the height control. The torch off macro runs as in
  a cut, with the raise. The X Y moves, the rapids, the `F` and each `G4` of
  the program are the same. Thus the header asks for plate under each pierce
  point. The guide gives no dry run condition for `L38` (3.1 p152), so a
  program with `L38` says that it can fire, and the option asks for the macro
  if the table has one. Dropped: to refuse `L38`, because a table can have no
  macro.
- **The header asks to select the torch.** `G54` to `G57` select a head with
  its offset (3.1 p140). After work with a pen or a drill, that offset can
  still be active, and the program does not write `G54` (above).
- **An option holds one command.** `L38` / `L39`, or `M` and a number. The M
  codes that WinCNC itself uses (M11 to M14, M17, M18, M28, M29, M37, M98,
  M99; 3.1 p165-168) are refused. `M0`, `M1`, `M2` and `M30` are refused too:
  they are the stops and the program ends of RS-274. A table that has one of
  them has it as a macro with that meaning, and a program that stops at a
  torch command can leave the torch in a wrong state.
- **A millimetre program needs one more confirmation** (`metricHeights`).
  The control keeps the pierce height "in units of measure" (3.1 p56), its
  default unit is inch (3.1 p59), and no manual says if `G22` converts the
  heights and the raise. A height that is read in the wrong unit can put the
  torch on the plate. An inch program does not need the option.
- **Heights and delay are notes.** The THC configuration of the control has
  the pierce height, the cutting height and the pierce delay (3.1 p55-57).
  The program states the values of the operation for the operator to
  compare, and commands none. The pierce delay can be a `G4` of the program
  if the user says so. Each height has its unit, `IN` or `MM`, because the
  operator copies it by hand.
- **One program asks one height and one delay.** The control runs the
  whole program with the one material that the operator selected, and the
  program has no stop. A later operation that states a different pierce
  height, cutting height or (when the control does it) pierce delay is
  refused: post one file for each operation. A value that only a later
  operation states is refused in the same way, because the operator would
  read its note after the first cut. A value that only the first operation
  states is permitted. Dropped: one header note "read all SET AT THE CONTROL
  lines before the start", because nothing makes the operator do it.
- **The notes for the control stand at the first cut that runs.** In a
  partial program an operation with only skipped cuts writes no `SET AT THE
  CONTROL` line. Before, its heights stood in the file ahead of the heights
  of the cut that runs, and an operator could set the wrong ones.
- **A feed is never written as zero.** A millimetre feed has three decimals,
  as in the other posts (#9426), and an inch feed has two. A feed that would
  be written as `F0.0` is refused by name.
- **Each cut states its `F`.** WinCNC stores the feed of an arc apart from
  the feed of a line (3.1 p131), so a feed that changed only on a line could
  leave an old feed on the next arc.
- **A stated feed is necessary.** The THC configuration has a feed rate
  (3.1 p55), but no manual says that a program with no `F` uses it.
- **The program and the saved entry both have a feed, and the post says so.**
  The torch on macro of a table can set the feed of the saved entry. Each cut
  after it has its own `F`, and an `F` sets the feed from its line on (3.1
  p131). By the guide, the `F` of the program is then the feed of the cut.
  This was read, not measured at a table, so the header asks the operator to
  compare the two. Dropped: to write no `F` (then the feed is not known).
- **The header asks for Piercing Height on Enable.** When it is disabled,
  "'Touch' is ignored and the torch fires from whatever height it is at"
  (3.1 p56). A program cannot see this setting, so the note is always
  written.
- **The order is rapid, touch-off, torch on, pierce delay, cut.** The program
  writes the touch-off and the delay only if no macro does them. It agrees
  with 3.1 p56 (touch, raise to the pierce height, pierce; the delay is a
  pause after the torch fires and before the cut) and with Techno p20-21. The
  move from the pierce height to the cutting height is the control's.
- **Touch Distance is not a note in the program.** The control skips a touch
  that is nearer to the last one than this distance (3.1 p56). The macros of
  a table can ignore the setting: a user of such a table confirms that theirs
  touch at each pierce.
- **The option for the height control says when not to confirm it.** The post
  writes no command that starts or ends the height control. A user of such a
  table confirms that their torch macros need none: it follows the mode of
  the saved entry. If a program for a different table must call one, the
  option stays unconfirmed and the program stays refused. Dropped: options
  for such commands with a guessed place.
- **`L38` and `L39` can be replaced.** A line of `CNC.MAC` overrides a
  built-in command (3.1 p112; the example there is a G code). The options say
  where to look. Dropped: `~L38` to force the built-in command, because the
  maker of the table replaced it for a reason that is not known here.
- **`I` and `J` are both written, also when one is zero.** A word that is
  not there keeps its last value (3.1 p136).
- **A full circle is two half circles.** The manuals give a full circle only
  as an arc with no X and Y (3.1 p136), and do not say what equal ends do.
- **Each value has a decimal point.** "A value with no decimal is read as an
  integer value" (3.1 p131).
- **There is one work offset**, the X Y zero that the operator sets (Techno
  p15). A setup with a different offset is refused.
- **The extension is `tap`.** `filetype=*.tap;*.nc` (3.1 p75, 2.5 p51).
- **The line end is CR LF.** This is a choice. No manual states it. WinCNC
  runs on Windows, and its Edit button opens Notepad (Techno p12).
- **An edge start is refused**: the touch-off needs plate below the torch.
- **A THC lock, a center punch mark and a signal are refused** by the
  engine, because the post does not have those hooks. `D1` on a move turns
  height control off (3.1 p136), but no manual says how it acts together with
  the macros of the table.

**The machine file.** X 65 in, Y 122 in, 1000 in/min for rapid and cut, no
rotary axis and no spindle are from the catalog. The catalog says "65 x 122"
and "X, Dual Y, and Z", and does not say which axis is the long one. The file
takes the printed order, and its description asks the owner to confirm it.
The catalog gives no Z travel and no Z speed. The file states none. A
user of such a table confirms that Y is the long axis. The soft limits of a
table can differ from the catalog. The shared file keeps the catalog, because
one table is not each table, and its description tells the owner to compare
`hilim`. A move past a soft limit is an error at the control, and the move
does not run (3.1 p32).

**What a user of such a table confirmed** (private answers and files; no
value of them is here). It is one table: each fact that comes only from there
stays a setting that the user confirms.

| Subject | Answer | Manual | Result |
|---|---|---|---|
| File type | the control opens the file type that the post writes | 3.1 p75 | confirmed |
| Unit | inch | 3.1 p59 | confirmed; the post still writes `G20` |
| `I` `J` from the start of the arc | yes | 3.1 p64 | confirmed; a table with `arcs= A1` reads them as absolute |
| Arc tolerance | a setting of the table | 3.1 p64 | a test holds each arc of the plate goldens under the default 0.01 |
| Long axis | Y | 3.1 p80, p92 | confirmed |
| Soft limits | a setting of the table | 3.1 p80, p91 | they can differ from the catalog; the control stops a move past them |
| X Y zero | the operator sets it at the control | 3.1 p142 | agrees with "no work offset in the program" |
| Saved THC configuration | for each material: feed, volts, heights, delays, touch distance | 3.1 p55-57 | the post writes none of them but the feed, and the pierce delay if the user says so |
| Touch-off | the torch on macro does it, if Piercing Height is enabled | 3.1 p54, p56 | `touchOffBy` = the torch on macro; the program writes no touch-off |
| Pierce delay | the torch on macro waits for the delay of the saved entry | 3.1 p56 | `pierceDelay` = control; a `G4` of the program would be added to it |
| Raise after torch off | the torch off macro does it | 3.1 p93 | `torchRaise` = control |
| Height control | enabled in the settings; no separate start or end | 3.1 p57 | `heightControl` = control |
| `L38` | a macro replaces it, with no touch-off and no dry run test | 3.1 p112, p152 | the option asks for the torch on macro, not for `L38` |
| Dry run | the whole program with the torch off; the plate is still touched | not described in 3.1 | the header and the first-test page say it |
| Start and end of a file | nothing is added | 3.1 p71 | - |

A different table can have other macros under the same numbers. Thus the
torch options keep no default.

**The file extension (part of #1918).** The Post dialog already proposed the
extension that the post declares (#258). The browser download did not: it
wrote `.nc` for each post. It now uses the declared one
(`post_file::download_name`). After a change of the post, the Post dialog
keeps the name that the user or an earlier post gave, with its old
extension: that part of #1918 stays open. The download always takes the
extension of the active post, also for the name of an earlier post, because
a page has no dialog in which the user can correct it.

**Where a manual and the notes of #1918 disagree**, the manual wins: the
notes ask for `G91.1`, and no manual has it.

**Dropped.** `G53` before a rapid (it lifts the vertical axes, 3.1 p140):
its direction is not sure on a machine that is not homed, and the control
owns Z. The router post: it stays in #1918.

**For the user of the table to confirm:** the questions in
`docs/user-guide/shopsabre-sidekick-10-first-test.md`.

**Cost to change later.** Low. The words are in one script. A confirmed
torch command can become the default of its option, in a change that names
the source.
