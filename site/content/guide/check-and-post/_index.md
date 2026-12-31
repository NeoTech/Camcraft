+++
title = "Check and post"
description = "Inspect the simulated cut, check the operation order and write the NC program."
sort_by = "weight"
weight = 4
+++

Use [Simulate and Deviate](@/guide/operations/_index.md#checking) to inspect
the cut against the stock and model. Check the
[order of operations](@/guide/check-and-post/order-of-operations.md)
before posting.

To inspect an existing program, choose **File > Open G-code…** or drop
a single `.nc`, `.ngc`, `.tap`, `.gcode` or `.i` file into the view.
Check the control, stock, work offset and fixtures. Enter the actual
starting point in the first work coordinate system, in millimetres.
For a return move, expand **Reference positions** and give the machine
coordinates the control uses. Assign each missing T number to a
document or catalog tool, or choose **Load library…** for a
`.camtools` file. These assignments last for this run only.

Confirm the starting point and choose **Start playback**. Click a line
or a finding in **Issues** to pause there. **Follow** keeps the active
line in view. **Models** overlays the project solids on the cut. Turn
it off to see grooves or gouges that the finished model can hide.
Without a target model the stock still shows the cut, but **Deviate**
cannot measure it. **Stop** returns to the document.
Playback leaves the project and the opened program unchanged.

The clock estimates motion and dwell time. A dwell after a move keeps
the tool at that position and highlights the pause in the program.
Check **Issues** for pauses with no preceding move and for program
stops whose duration is unknown. On a lathe, enter X as a radius in
millimetres even when the program specifies diameters. The turning
cut follows the tool as it moves.

For a boring bar with orientation Q3, the default cutting shape is
the round nose. If the passes are spaced farther apart than its
diameter, this can leave rings in the simulation. When you know the
edge dimensions, select **Straight boring edge** for that T number.
Enter the straight tangent length in millimetres and the angle from
the inward radial direction toward positive Z. The simulation rounds
both ends with the tool's nose radius. Check that the shape fits your
insert. The holder and shank never count as cutting edges. Changing
the tool clears the entry. The edge requires nonnegative work X at
the nose centre throughout the move. To see inside a bore, clear
**Tool body** in the G-code window. The edge stays visible.

### Follow a turning path

Start playback and turn on **Paths** in the program window. Select
**Current only** to keep just the active tool section in the 3D view.
If the lines cover the insert, choose **One move** to see just the
current feed or rapid. In a turning or mill-turn simulation, use
**Display > Playback options > Active move only** for the same view.
The line disappears during a dwell. Use **Issues** to review warnings.

**Path map** opens a separate plot that keeps the surrounding moves
visible even with **One move** selected. You can also open it with
**Display > Playback options > Toolpath map** during simulation of
a turning or mill-turn setup.

Choose **XZ** for an axial view or **XY** to look down the spindle.
If a turning operation approaches along Y, choose **YZ**. The letters
refer to program axes before any view rotation. **Auto** picks a plane
for the operation. **Full travel** fits approaches and retracts.
Click or drag along a line to seek and pause. **Points** adds snap
targets at move starts and ends. Where starts overlap, the map
favours the time closest to the playhead. Use the comma and period
keys to step between moves.

Use **Feeds** and **Rapids** to filter motions. Dashed lines show
rapid travel. **Connections** controls transfers between operations
where the clock includes them. **To tip** keeps the path travelled
so far, **From tip** shows the path ahead, and **Active** isolates the
current motion. **All** returns to the operation view.
On long paths the map can show a window around the active move.
Curves are drawn in short segments. A crossing in the plot does
not tell you whether two objects touch.

For a mixed setup, try **Display > Projection > Horizontal spindle**.
Use **Display > Playback view > Frame turning stock** to bring the
workpiece into view. In a shaded view, select **Transparent holder**
to see through the shank and holder while the cutting faces stay
solid. Wireframe keeps the complete outline. A tool without separate
cutting faces keeps its usual appearance. Select **Cutting edges only**
to show just the recognised insert or flute faces.
**Programmed point** controls the cursor separately.

**Spindle section** in the same menu replaces the map with a slice
of the simulated stock through the spindle axis. Check the plane and
grid spacing. An off-centre feature can miss this plane, and a thin
feature can fall between grid samples. The design outline, when
available, is a reference. The slice cannot establish chuck or
holder clearance. All these displays leave the cut and checks alone.

### Inspect a flagged lathe block

In an imported lathe program, choose **Next flag** or **Previous flag**
to pause on a flagged block. Enable **Pause at flags** to catch short
moves during playback, including reverse and repeat. Press Play to
continue. The triangles on the time bar locate the first timed
motion in each flagged block. **Issues** includes the full messages,
untimed findings and program-wide limits.

The map highlights a contact or an unchecked move only when the line
contains one motion. A cycle may have several. A flag gives a source
block, not a precise contact point. A rapid in stock indicates that
the simulated cutter entered remaining material. An unjudged rapid
has no clearance verdict. Lathe stock checks do not establish
clearance for the shank, holder or workholding, even when those
bodies appear in the view. A machine limit can also be flagged
without contact.

### Post a program

[Posting](@/guide/check-and-post/posting.md) explains the post processors
and the [verification checks](@/guide/check-and-post/posting.md#what-is-checked-before-anything-is-written)
that must pass before CamCraft writes a program. Choose the appropriate
[machine type](@/guide/check-and-post/machines.md) and post for the job.
If a check refuses the program, read the
[refusal](@/guide/reference/refusals.md) before trying again.
