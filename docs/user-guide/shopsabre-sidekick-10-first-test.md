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
| Torch height control | Confirm that the control or its macros switch it on and off |
| Torch raise after a cut | Confirm that the control or its macros raise the torch before the next rapid |
| Pierce delay | The control (THC configuration) or the program (`G4`) |
| Heights in a millimetre program | Only for a program in millimetre. Confirm that the heights and the raise stay correct after `G22`. If you do not know, post in inch |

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

## Step 1 - check the file

1. Open the `.tap` file in a text editor. Find your torch commands.
2. Load it in WinCNC. Write down the text of each error.
3. Use Simulate in the File menu. Compare its smallest and largest X and Y
   with the part.

## Step 2 - dry run with the torch off

1. Set the plasma power supply to off. Shut off its air. Do this also if
   your screen has a "Dry Run" button: no manual says what the button does.
2. Raise the torch well clear of the plate. Set the X Y zero.
3. Run the program. Keep one hand on the emergency stop.
4. Check that the size is correct, that each arc turns the correct way, and
   that the torch goes up before each rapid.

## Step 3 - cut on scrap

1. Select the material in the Torch Height Control window. Compare its
   values with the notes in the program.
2. Cut a small square with one hole in scrap.
3. Measure the part. Report the sizes and the kerf.

## Open questions

The first user gave the settings file of the control. It answers these: the
table works in inch, Y is the long axis, the control reads `.tap` files, and
the control has a raise of 0.5 in after torch off. Please answer the rest in
issue #9537:

1. Which commands fire the torch, put it out and touch the plate? The lines
   of the `CNC.MAC` file that start with `M6` are sufficient, together with
   the files that those lines call.
2. Does the torch on macro also do the touch-off?
3. Does the torch go up 0.5 in after each cut?
4. Which pierce delay, pierce height and THC mode does the Config window
   show for the material that you cut?
5. Must a program write `L36` and `L37` (height control on and off), or do
   the macros do that?
6. What does the "Dry Run" button do?
7. What is the Z travel?
8. Does the control read the file with no error (CR LF line ends)?
9. Only if you want millimetre programs: are the heights of the THC
   configuration still in inch after `G22`?

When the test is done, report it with the "Machine support report" issue
form.
