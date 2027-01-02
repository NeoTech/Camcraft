# Probe operation: where each post keeps the result

The Probe operation touches the part with a touch probe and measures it. In
**Bore** and **Boss** mode it measures the centre of the feature on X and Y,
and also the X and Y diameter error: the measured width minus the nominal
diameter, in the program's unit (mm or inch). A positive error means that
the feature is larger than nominal, a negative error that it is smaller.

The program keeps each value in a parameter of the control. The table names
the parameters for each post. On a bore or a boss the centre deviations are
the first two parameters (X, then Y), and the diameter errors are the next
two.

| Post | Centre deviation X, Y | Diameter error X, Y | Where you read the values |
|---|---|---|---|
| Tormach PathPilot | `#190`, `#191` | `#192`, `#193` | A `DEBUG` line for each value, without a stop |
| LinuxCNC | `#190`, `#191` | `#192`, `#193` | A `DEBUG` line for each value, without a stop |
| Fanuc | `#190`, `#191` | `#192`, `#193` | Measure only: the `#3006` stop names them |
| Haas | `#190`, `#191` | `#192`, `#193` | Measure only: the `#3006` stop names them |
| Doosan DNM | `#190`, `#191` | `#192`, `#193` | Measure only: the `#3006` stop names them |
| Mach4 | `#190`, `#191` | `#192`, `#193` | Measure only: the `#3006` stop names them |
| Mazak | `#190`, `#191` | `#192`, `#193` | Measure only: the stop comment before `M00` names them |
| Siemens 840D | `R90`, `R91` | `R92`, `R93` | Measure only: the `MSG` before `M0` names them |

- On the Haas post the first parameter is the post option
  `probeResultVar` (190 when it is not set). The diameter errors follow the
  deviations: with `probeResultVar` 500 they are `#502` and `#503`. A value
  that would land outside the common variables (`#100`-`#199`,
  `#500`-`#999`) or on a trip variable is refused when you post.
- The Fanuc-style controls (Fanuc, Haas, Doosan DNM, Mach4, Mazak) and the
  Siemens 840D show a message only with a stop. When the operation sets a
  work offset, the program does not stop for the values: read the
  parameters on the control's variable page.
- The diameter error is reported only. It has no tolerance test, and it does
  not change a work offset or a tool offset.
- A slot or a rectangle that is measured on one axis only has one deviation
  and one diameter error: on a Y slot they are `#190` and `#191`.

## "Probe work offset" of a setup: its clearance

A setup with **Probe work offset** on has a Probe operation as its first
operation. It touches the top of the stock of the setup and sets the work
offset. Its clearance is 25 mm over the stock that it touches, or the
clearance that you set when that is higher.

Stock that a setup before it cut can stand higher beside the block of this
setup. An example is a small block of its own in the same hold as a higher
block that an operation before the probe cut.

CamCraft can raise the clearance over that stock. It does so only for a probe
that goes straight down to one touch: the mode **Face** with the direction
**-Z**, which is the one that **Probe work offset** makes. When you change the
probe to another mode (another direction, an edge, a corner, a bore, a boss, a
pocket), the clearance is never raised, and the points below about a raised
clearance do not apply. Set a clearance over that stock yourself.

- CamCraft refuses a program whose probe starts under the top of that stock,
  or at the height of its top. When the path of the probe is generated and
  the clearance is one that would be refused for this, CamCraft raises it to
  25 mm over that stock. A clearance that would not be refused stays as you
  set it.
- A block of a setup before it is read for this only when an operation cuts
  before the probe in the program. With no cut before the probe, CamCraft
  gives a note for that block when you post: set a clearance over it
  yourself.
- You see the raised height in the path, in the `CLR` column of the setup
  sheet, and in the first rapid of the program. The heights page of the
  operation still shows the clearance that you set.
- The clearance is raised only when the Z travel and the Z stroke of the
  machine have room for it. With no room it stays as you set it. A program
  whose probe starts under the stock that stands is then refused when you
  post, and the message names the height of that stock. Set a clearance
  between that stock and the end of the stroke, and generate the probe
  again.
- The clearance is raised only when the probe can go straight down from there
  to its touch. When a block stands over the touch, or so near that the body
  of the probe meets it, the clearance stays as you set it, and the program
  is refused when you post. The block of an earlier setup counts as uncut
  here, also where an operation took the metal away. Only the stock that you
  set for this setup, or that it takes over, shows that the place over it is
  free. Check the stock of the setups before this one: an example is a block
  in a setup with no operation. Or set a clearance over the stock yourself.
- The spindle of the machine goes down with the probe. When the machine
  states no spindle body, CamCraft does not know how wide it is: then no
  block in the setup may stand higher than the spindle nose at the touch,
  also one far from the probe. Else the clearance stays as you set it, and
  the program is refused when you post.
- The way down of a raised probe is read again at each post, in the preview
  and in verify. When you make the block of another setup higher after the
  path was generated, and the way down is not clear any more, the program is
  refused. The message names the probe. Generate it again.
- The room is counted with the paths that the setup has when the probe is
  generated. The probe is the first operation of its setup, so at the first
  generation the operations after it have no path yet. When one of them goes
  much lower, the Z slide can be too short for both. The post is then
  refused for the length of the slide, and a second line names the probe,
  the height of the stock and the height that the probe went to. Generate
  the probe again: it then keeps the clearance that you set.
- When you change the machine after the path was generated, the raised
  clearance can be past the Z stroke of the new machine. The post is then
  refused. The message names the probe, the height of the stock and the end
  of the stroke, and says to set a clearance between the two.
- The touch point, and so the height that the work offset gets, does not
  change.
