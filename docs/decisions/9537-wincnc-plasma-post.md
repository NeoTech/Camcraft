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
3.1r9 is not known here.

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
- **Heights and delay are notes.** The THC configuration of the control has
  the pierce height, the cutting height and the pierce delay (3.1 p55-57).
  The program states the values of the operation for the operator to
  compare, and commands none. The pierce delay can be a `G4` of the program
  if the user says so.
- **Each cut states its `F`.** WinCNC stores the feed of an arc apart from
  the feed of a line (3.1 p131), so a feed that changed only on a line could
  leave an old feed on the next arc.
- **A stated feed is necessary.** The THC configuration has a feed rate
  (3.1 p55), but no manual says that a program with no `F` uses it.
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
The catalog gives no Z travel and no Z speed. The file states none.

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
