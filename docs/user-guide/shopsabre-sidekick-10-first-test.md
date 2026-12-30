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
| Torch on command | The macro that fires the torch. `L38` only if your table has no such macro |
| Torch off command | `L39`, or the macro that puts the torch out |
| Who touches the plate | The torch on macro, or the program. Open the file of the torch on macro to find out (below) |
| Touch-off command | Only if the program does it: the macro that finds the plate and sets the pierce height. If the torch on macro does it, leave this empty |
| Torch height control | Confirm that the control or its torch macros switch it on and off. If a program for your table must call a macro for this itself, do not confirm it: the post cannot write that command |
| Torch raise after a cut | Confirm that the control or its macros raise the torch before the next rapid |
| Pierce delay | The control (THC configuration) or the program (`G4`) |
| Heights in a millimetre program | Only for a program in millimetre. Confirm that the heights and the raise stay correct after `G22`. If you do not know, post in inch |

**Look into the torch on macro.** `CNC.MAC` names the file that each command
runs. The name of a macro does not prove what it does. Open the file and
answer these questions:

| Question | If yes |
|---|---|
| Does it move Z down until the touch input trips, or run the touch-off macro? | "Who touches the plate" is the torch on macro. If the program also wrote the touch-off, the torch would touch the plate two times at each pierce. The post refuses that |
| Does it wait for the pierce delay of the saved entry? | "Pierce delay" is the control. If the program also waited, the two times would add up |
| Does it leave out the arc when the dry run is on? | You can use the dry run. If not, the torch can fire in a dry run: set the plasma power supply to off for it |

A user of such a table confirms that the three answers are yes for their
torch on macro. Your table can be different.

A line of `CNC.MAC` can also replace a command that is built into WinCNC. Look
for a line that starts with `L38=` or `L39=`. If there is one, that word runs
the macro on that line. A user of such a table confirms that theirs has a
line for `L38`, and that this macro does not touch the plate and does not
look at the dry run. On such a table use the torch on macro, not `L38`.

The post writes no command that starts or ends the height control. If a
program for your table must do that, do not confirm "Torch height control".

Read these lines of `WINCNC.INI` (do not change them):

| Line | What it tells you |
|---|---|
| `THC=` | `L` is the raise after torch off, `S` the pierce delay in seconds, `O` the output that fires the torch |
| `hilim=` | The soft limits. If they are not X 65 and Y 122 in, edit the travel in your copy of the machine file |
| `arcs=` | If this line has `A1`, stop: the control reads `I` and `J` as absolute, and this post writes them from the start of the arc |
| `unit=` | The unit of the control. No line means inch |

If the raise is smaller than the height that a cut part can tip up to, raise
the question before you cut.

State a cutting feed in the Plasma Profile operation. Set the compensation
to computer.

## What the post writes

One contour in inch. `M71` (torch on) and `M72` (torch off) are invented
numbers. Your table has its own, so do not copy these. They stand for the
macros of the table, and the torch on macro touches the plate itself:

```
G20
G90
G40
[CUT 1 - C0 OUTER]
G0 X0.0 Y0.0
M71
G1 X1.0 Y0.0 F100.0
G1 X1.0 Y1.0 F100.0
M72
[END OF PROGRAM]
```

If the program does the touch-off, its command is on a line of its own
before `M71`.

- `G22` is millimetre and `G20` is inch. `G21` is centimetre in WinCNC, and
  the post never writes it.
- There is no Z word, no work offset and no `M30`. The program ends at the
  end of the file. The torch stays at the end of the last cut.
- The pierce height, the cutting height and the pierce delay are notes in
  `[ ]`. Compare them with the THC configuration of the control. Two
  operations with different values are refused: post one file for each. A
  value that only a later operation states is refused too: state it in each
  operation.

## The saved entry of the material and the program

WinCNC keeps a saved THC configuration for each material. This is who gives
what:

| Setting | Who gives it |
|---|---|
| Pierce height, cutting height, target volts, THC mode, THC active delay | The saved entry. The post writes none of them |
| Pierce delay | The saved entry or the program, as you state in the option. If the program does it, set 0 in the saved entry |
| Cutting feed | Both. The saved entry has a Feed Rate, and the torch on macro can set it. Each cut after it has its own `F`. By the WinCNC 3.1 guide (page 131), an `F` sets the feed from its line on. Nobody measured it at a table. Before you cut, set the Feed Rate to the `F` of the outlines |
| Material | You select it at the control. The program cannot select it |

Two settings of the saved entry change the touch-off:

- **Piercing Height** must be on Enable. When it is disabled, the control
  ignores the touch-off, and the torch fires from the height that it is at.
- **Touch Distance** is the smallest distance from the last touch at which
  WinCNC touches the plate again. The macros of a table can ignore it and
  touch at each pierce. It matters where the plate is not flat.

## Step 1 - check the file

1. Open the `.tap` file in a text editor. Find your torch commands.
2. Raise the torch well clear of the plate and of each clamp. Then load the
   file in WinCNC. Write down the text of each error. When a file is loaded,
   ENTER or the start button starts the machine (3.1 pages 13, 19 and 25).
   Do not push them in this step. The first move of the program is a rapid
   at the height that the torch is at: the program does not raise the torch
   first.
3. Use Simulate in the File menu. Compare its smallest and largest X and Y
   with the part.

## Step 2 - dry run with the torch off

A user of such a table confirms that the "Dry Run" button goes through the
whole program with the torch off. The WinCNC 3.1 guide does not describe the
button. The torch on macro decides what is left out, so your table can be
different. For that user:

| In the dry run | What |
|---|---|
| The same as in a cut | each X Y move, the rapids, the `F` and each `G4` of the program, the raise after torch off |
| **Still moves** | **the torch goes down and touches the plate at each pierce point** if Piercing Height is on Enable, then it goes to the pierce height |
| Left out | the arc, the pierce delay of the saved entry, the move to the cutting height, the height control. The torch follows the cut at the pierce height |

1. Home the machine. The position and the soft limits are correct only after
   that (3.1 pages 27 and 32). Do it again after an emergency stop.
2. Put a flat plate on the table. There must be plate under each pierce
   point, also under those inside the holes. Without plate the torch
   continues down.
3. Raise the torch well clear of the plate and of each clamp. The first
   rapid runs at this height. Set the X Y zero.
4. If the table has a pen or a drill, select the torch. The screen shows the
   active head (`G54` to `G57`). It must be the one of the torch, or the
   program runs at a different place.
5. Select the material.
6. Set Dry Run to on. Look at the button before **each** run, also before a
   real cut: WinCNC can keep such a switch as it was when it was closed (3.1
   page 102).
7. Shut off the plasma air. Set the plasma power supply to off only if the
   touch-off works without it. Ask the maker of the table if you do not know:
   if the touch signal needs the supply, the torch does not stop at the
   plate. If your torch on macro does not leave out the arc, the supply must
   be off. If the two are true, do not do a dry run.
8. First run in the air: set Piercing Height to Disable. The control then
   ignores the touch-off (3.1 page 56), if the macros of your table obey that
   setting. Run the program with one hand on the emergency stop. If the
   machine stands still at the first pierce point, stop it: a torch on macro
   can wait there for the arc signal, and that shows that Dry Run was not on.
9. Set Piercing Height back to Enable. Do this also if you stopped the first
   run early.
10. Second run, with the touch on the plate: run the program again. Keep one
    hand on the emergency stop.
11. Check that the torch touches the plate **one** time at each pierce, that
    the size is correct, that each arc turns the correct way, and that the
    torch goes up before each rapid.
12. Read the feed on the screen during a long cut. Compare it with the `F` of
    the program.

## Step 3 - cut on scrap

1. Set Dry Run to off. Select the material in the Torch Height Control
   window. Compare its values with the notes in the program, and its Feed
   Rate with the `F` of the cuts. Check that Piercing Height is on Enable.
2. Cut a small square with one hole in scrap.
3. Measure the part. Report the sizes and the kerf.

## Open questions

A user of such a table answered most of the first questions: the table works
in inch, Y is the long axis, the control reads `.tap` files, the torch on
macro does the touch-off and the pierce delay, the torch off macro does the
raise, the height control needs no command of the program, and the dry run
goes through the whole program with the torch off. Please answer the rest in
issue #9537:

1. Does the touch-off work when the plasma power supply is off?
2. In the dry run, does the torch touch the plate one time at each pierce,
   and does it go up before each rapid?
3. Does the control read the file with no error (CR LF line ends)?
4. Which feed does the screen show during a long cut?
5. What is the Z travel?
6. Only if you want millimetre programs: are the heights of the THC
   configuration still in inch after `G22`?

When the test is done, report it with the "Machine support report" issue
form.
