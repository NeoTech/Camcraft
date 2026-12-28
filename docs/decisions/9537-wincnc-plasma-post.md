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
control (`WINCNC.INI`) and a picture of its main screen. They are private
and are not in the repository. "The user's control file" below is that
file.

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
  refuses until the user states: torch on, torch off, touch-off, and who
  does the height control, the raise after a cut and the pierce delay.
- **`L38` needs a touch-off macro.** It is torch on only, and with no touch
  "the torch fires from whatever height it is at" (3.1 p56). The option
  `none` is for a torch-on macro that does the touch-off itself.
- **An option holds one command.** `L38` / `L39`, or `M` and a number. The M
  codes that WinCNC itself uses (M11 to M14, M17, M18, M28, M29, M37, M98,
  M99; 3.1 p165-168) are refused.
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
  refused: post one file for each operation.
- **Each cut states its `F`.** WinCNC stores the feed of an arc apart from
  the feed of a line (3.1 p131), so a feed that changed only on a line could
  leave an old feed on the next arc.
- **A stated feed is necessary.** The THC configuration has a feed rate
  (3.1 p55), but no manual says that a program with no `F` uses it.
- **The program and the saved entry both have a feed, and the post says so.**
  3.1 and Techno do not say which one the control uses when a program with an
  `F` runs with a material selected (the older guides were not read again
  for this point). The header asks the operator to compare
  the two, and the first-test page tells how to find the answer in a dry
  run. Dropped: to write no `F` (then the feed is not known at all), and to
  say that the `F` wins (a guess).
- **The header asks for Piercing Height on Enable.** When it is disabled,
  "'Touch' is ignored and the torch fires from whatever height it is at"
  (3.1 p56). A program cannot see this setting, so the note is always
  written.
- **The order is rapid, touch-off, torch on, pierce delay, cut.** It agrees
  with 3.1 p56 (touch, raise to the pierce height, pierce; the delay is a
  pause after the torch fires and before the cut) and with Techno p20-21. The
  move from the pierce height to the cutting height is the control's.
- **Touch Distance is not a note in the program.** The control skips a touch
  that is nearer to the last one than this distance (3.1 p56). The post
  writes the touch-off at each pierce, and the first-test page says that the
  control can skip it.
- **The option for the height control says when not to confirm it.** The
  macro list of a table can have separate macros that start and end the
  height control. The post cannot write them, and no manual gives their
  place in a program. If a program must call them, the option stays
  unconfirmed and the program stays refused. Dropped: options for these
  macros with a guessed place.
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
The catalog gives no Z travel and no Z speed. The file states none. The
user's control file settles the axis: Y is the long one. Its soft limits are
X 63 and Y 123 in, so they are not the 65 x 122 of the catalog. The shared
file keeps the catalog, because one table is not each table, and its
description tells the owner to compare `hilim`. A move past a soft limit is
an error at the control, and the move does not run (3.1 p32).

**What the user's control file and screen say** (it is one table; each fact
that comes only from there stays a setting that the user confirms):

| Subject | The file or the screen | Manual | Result |
|---|---|---|---|
| File type | `*.TAP` and `*.NC` | 3.1 p75 | confirmed |
| Unit | no `unit=` line, the screen shows IN | 3.1 p59 | inch confirmed; the post still writes `G20` |
| `I` `J` from the start of the arc | no `arcs=` line | 3.1 p64 | confirmed; a table with `arcs= A1` reads them as absolute |
| Arc tolerance | 0.02 in | 3.1 p64 | more than the default 0.01; a test holds each arc of the plate goldens under 0.01 |
| Long axis | Y (`table=`, `hilim=`, the viewer) | 3.1 p80, p92 | confirmed |
| Size | X 63, Y 123 in | 3.1 p80 | different from the catalog (65 x 122) |
| Soft limits | on | 3.1 p91 | a program that is too large is stopped |
| X Y zero | the screen has "XY Zero" and shows G92 | 3.1 p142 | agrees with "no work offset in the program" |
| Torch output | `THC=` names the output that is marked as the torch | 3.1 p93, p152 | the built-in `L38` and `L39` act on this output; the macro list of the table replaces `L38` (below) |
| Raise after torch off | 0.5 in | 3.1 p93 | the control has a raise; "Torch raise" = control is correct if the torch off command is `L39` or a macro that uses it |
| Pierce delay | 0 s in the file; the screen has a material list, and each material has its own delay | 3.1 p56, p93 | "Pierce delay" = control is possible; the value of the selected material must be read at the table |
| Height control | starts at 85 percent of the programmed speed | 3.1 p93 | it exists; what switches it on (the material's mode, `L36` or a macro) is not known |
| Touch-off | an input and an output are marked for it | - | it exists; its macro is not in this file |
| Start and end of a file | no `cmdstart=`, no `cmdend=` | 3.1 p71 | nothing is added to the program |
| An error in a line | `errorabort` is on | 3.1 p74 | the control stops the file and runs its abort macro |
| Rapid | X Y 1300, Z 200 in/min | 3.1 p62 | the machine file keeps the 1000 of the catalog and no Z speed |

**What a user of such a table confirmed later** (private answers and files;
no value of them is here):

| Subject | Answer | Manual | Result |
|---|---|---|---|
| Dry run | it goes through the whole program with the torch off | not described in 3.1 or Techno | the first-test page uses it, and keeps the power supply off for the first run |
| Saved THC configuration | for each material: feed, volts, heights, delays, touch distance | 3.1 p55-57 | the post writes none of them but the feed, and the pierce delay if the user says so |
| Height control | enabled in the settings | 3.1 p57 | not known: if a program must also start and end it |
| Macro list (`CNC.MAC`) | separate macros for the torch, the touch-off and the start and end of the height control; `L38` is replaced by a macro | 3.1 p54, p112 | the options say to look for this; the list does not say what a macro does |

The macro list calls other files, and those are not known here. Thus the
torch options keep no default.

**The file extension (part of #1918).** The Post dialog already proposed the
extension that the post declares (#258). The browser download did not: it
wrote `.nc` for each post. It now uses the declared one
(`post_file::download_name`). A name that the user or an earlier post gave
stays as it is, also after a change of the post.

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
