## #714 - Indexed A on a grblHAL mill

The `grblHAL 4-axis` example pairs the existing grblHAL post with one
work-turning table about +X. The model selects indexed posting. Keep its
model name when calibrating a copy. The example assumes homed machine Z0
is the safe retract. Set it for the installation and measure the spindle
nose to the A centerline at that retract. Replace the example A travel
and resolution. The post refuses an angle between the stated steps.
The application checks the measured swing clearance before
posting. The controller must support automatic indexing and hold the table
at the programmed angle during cutting.

Start each program at upright A0. Align the effective Y0 Z0 of each work
offset with the centerline and its A0 with the upright home, including any
G92 offset. Use absolute degrees without rollover. The program retracts
in machine Z and leaves the last angle in place at M30. The operator can
restore the upright start after checking the setup for the next program.
Homing and rotary soft limits depend on the installation.
[grblHAL homing and soft limits](https://github.com/grblHAL/core/wiki/Changes-from-grbl-1.1)

The stream carries the tip and the tool axis in part coordinates. For a
reachable pose, subtract the selected WCS origin, then rotate the Y/Z
pair about X by the negative of the commanded tool angle. This maps the
tool axis onto +Z. Canonical A0 B180 faces straight down and indexes at
A180. The first traverse moves XY at safe machine Z. Linear feeds then use
the rotated coordinates and the stream's G94 feed. An initial feed
requires all three start parameters for that section. A rotary move
can omit Z only after the stream has established its modal Z. An explicit
A-180 keeps its direction. A full turn outside the accepted interval
of -180 to +180 degrees receives a refusal before pose conversion.
An indexed arc would
also need a transformed arc plane and center. An indexed canned cycle would
need verified drilling and return planes. Both receive named refusals.
[LinuxCNC rotary conventions](https://linuxcnc.org/docs/stable/html/gcode/machining-center.html)

The grblHAL command list includes G0, G53, G61, G90, G93 and G94. A-axis
support depends on the driver and configuration. Set G61 for the example
to request the programmed endpoints of the separate Z, A and XY moves.
The LinuxCNC reference specifies an inverse-time F word for each feed
block. A generic grblHAL installation supplies no verified agreement for
mixed rotary coordinates, wrap direction and block duration. Refuse both a
simultaneous section and a changing angle in an unmarked stream. Adding
wrapping would require that controller evidence and mixed-axis feed tests.
[grblHAL supported G-codes](https://github.com/grblHAL/core#supported-g-codes)
and [LinuxCNC motion and feed modes](https://linuxcnc.org/docs/stable/html/gcode/g-code.html#gcode:g93-g94-g95).
