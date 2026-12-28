# Testing the WinCNC plasma post on a ShopSabre SideKick 10

The post `wincnc-plasma.cps` ("WinCNC Plasma") and the machine file
`shopsabre-sidekick-10.mch` ("ShopSabre SideKick 10") are written from
public manuals and a catalog, not from a running table (#9537). Nobody has
run their output on a control. This page tells the first tester how to
check a program, and what to report.

The source and the page of each code are in
`docs/decisions/9537-wincnc-plasma-post.md`.

## Before you post: confirm the torch settings

WinCNC runs the torch by macros that the maker of the table writes. No
public manual gives the macros of ShopSabre. Thus the post refuses each
program until you set these post options. Read the commands in the manual of
your table, or in its `CNC.MAC` file. Do not guess them.

| Option | What to enter |
|---|---|
| Torch on command | `L38`, or the macro that fires the torch |
| Torch off command | `L39`, or the macro that puts the torch out |
| Touch-off command | The macro that finds the plate and sets the pierce height. `none` only if the torch on macro does this itself |
| Torch height control | Confirm that the control or its torch macros switch it on and off. If a program for your table must call a macro for this itself, do not confirm it: the post cannot write that command |
| Torch raise after a cut | Confirm that the control or its macros raise the torch before the next rapid |
| Pierce delay | The control (THC configuration) or the program (`G4`) |
| Heights in a millimetre program | Only for a program in millimetre. Confirm that the heights and the raise stay correct after `G22`. If you do not know, post in inch |

A line of `CNC.MAC` can replace a command that is built into WinCNC. Look for
a line that starts with `L38=` or `L39=`. If there is one, that word runs the
macro on that line, not the built-in torch on or torch off. A user of such a
table confirms that its `CNC.MAC` has a line for `L38`. The name of a macro
does not prove what the macro does. Open the file that the line calls.

`CNC.MAC` can also have separate macros that start and end the height
control. A user of such a table confirms that theirs has them. The height
control can be enabled in the settings, and a program can still have to call
these macros. Find out before you confirm "Torch height control".

Read these lines of `WINCNC.INI` (do not change them):

| Line | What it tells you |
|---|---|
| `THC=` | `L` is the raise after torch off, `S` the pierce delay in seconds, `O` the output that fires the torch |
| `hilim=` | The soft limits. If they are not X 65 and Y 122 in, edit the travel in your copy of the machine file. One SideKick 10 has X 63 and Y 123 |
| `arcs=` | If this line has `A1`, stop: the control reads `I` and `J` as absolute, and this post writes them from the start of the arc |
| `unit=` | The unit of the control. No line means inch |

If the raise is smaller than the height that a cut part can tip up to, raise
the question before you cut.

State a cutting feed in the Plasma Profile operation. Set the compensation
to computer.

## What the post writes

One contour, with the invented macros `M61` (torch on), `M62` (torch off)
and `M63` (touch-off):

```
G22
G90
G40
[CUT 1 - C0 OUTER]
G0 X0.0 Y0.0
M63
M61
G1 X10.0 Y0.0 F2500.0
G1 X10.0 Y10.0 F2500.0
M62
[END OF PROGRAM]
```

- `G22` is millimetre and `G20` is inch. `G21` is centimetre in WinCNC, and
  the post never writes it.
- There is no Z word, no work offset and no `M30`. The program ends at the
  end of the file. The torch stays at the end of the last cut.
- The pierce height, the cutting height and the pierce delay are notes in
  `[ ]`. Compare them with the THC configuration of the control. Two
  operations with different values are refused: post one file for each.

## The saved entry of the material and the program

WinCNC keeps a saved THC configuration for each material. This is who gives
what:

| Setting | Who gives it |
|---|---|
| Pierce height, cutting height, target volts, THC mode, THC active delay | The saved entry. The post writes none of them |
| Pierce delay | The saved entry or the program, as you state in the option. If the program does it, set 0 in the saved entry |
| Cutting feed | Both. Each cut has its `F`, and the saved entry has a Feed Rate. The WinCNC 3.1 guide and the Techno manual do not say which one the control uses. Set the Feed Rate to the `F` of the outlines before you cut. If the control uses its own feed, a small hole loses its slower feed |
| Material | You select it at the control. The program cannot select it |

Two settings of the saved entry change the touch-off:

- **Piercing Height** must be on Enable. When it is disabled, the control
  ignores the touch-off, and the torch fires from the height that it is at.
- **Touch Distance** is the smallest distance from the last touch at which the
  control touches the plate again. If the next pierce is nearer than this, the
  control does not touch again. The program still has its touch-off command.
  This matters where the plate is not flat.

## Step 1 - check the file

1. Open the `.tap` file in a text editor. Find your torch commands.
2. Load it in WinCNC. Write down the text of each error.
3. Use Simulate in the File menu. Compare its smallest and largest X and Y
   with the part.

## Step 2 - dry run with the torch off

1. If your screen has a "Dry Run" button, use it. A user of such a table
   confirms that the dry run goes through the whole program with the torch
   off. The WinCNC 3.1 guide and the Techno manual do not describe the
   button, and your table can be different. Thus also set the plasma power supply to off and shut off its
   air for this first run.
2. Raise the torch well clear of the plate. Set the X Y zero.
3. Run the program. Keep one hand on the emergency stop.
4. Check that the size is correct, that each arc turns the correct way, and
   that the torch goes up before each rapid.
5. Read the feed on the screen during a long cut. Write down if it is the `F`
   of the program or the Feed Rate of the saved entry.

## Step 3 - cut on scrap

1. Select the material in the Torch Height Control window. Compare its
   values with the notes in the program, and its Feed Rate with the `F` of
   the cuts. Check that Piercing Height is on Enable.
2. Cut a small square with one hole in scrap.
3. Measure the part. Report the sizes and the kerf.

## Open questions

The first user gave the settings file of the control. It answers these: the
table works in inch, Y is the long axis, the control reads `.tap` files, and
the control has a raise of 0.5 in after torch off. A user of such a table
also confirms that the dry run goes through the whole program with the torch
off, that the saved entry of a material has the feed, the volts, the heights
and the delays, and that the height control is enabled in the settings.
Please answer the rest in issue #9537:

1. What is in the files that the `M6` lines and the `L38` line of `CNC.MAC`
   call? The list alone does not say what each macro does. The files answer
   questions 2 to 4 too.
2. Does the torch on macro also do the touch-off?
3. Does the torch go up 0.5 in after each cut?
4. Must a program call the macros that start and end the height control, or
   write `L36` and `L37`, or do the torch macros do that?
5. Select a material, and dry run a program whose `F` is different from the
   Feed Rate of that material. Which of the two feeds does the screen show
   during a long cut?
6. What is the Z travel?
7. Does the control read the file with no error (CR LF line ends)?
8. Only if you want millimetre programs: are the heights of the THC
   configuration still in inch after `G22`?

When the test is done, report it with the "Machine support report" issue
form.
