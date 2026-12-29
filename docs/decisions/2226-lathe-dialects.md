## #2226 - Simulate two-axis turning programs on the document stock

**Decision.** Bind each T station to a document tool. Refuse a different
offset number because the document cannot supply that offset. Keep the
programmed control point for machine travel checks. For stock removal and playback,
reverse the G40 shift in `posting_nose` using the tool orientation. This
locates the nose centre or the middle of the blade edge. Use the native
turning profile and the same sampled field as playback at `DEFAULT_TEXELS`.
Require the active X position to be zero for axial G83 drilling. The
Tormach post uses straight moves for drilling.

Read machine X as a radius in millimetres even in diameter mode. Refuse
G28 or G30 when the reference and active work origin differ in machine Y.
Also refuse a change to a different Y origin after motion. Projecting
either move onto the XZ plane would hide travel along a third axis.

**Checks.** Sweep each rapid on a copy of the uncut field. Compare its
samples with the original mesh and the accumulated cuts. This avoids
copying the cut history for each rapid. Only feeds change the reported
stock. A thin wall or a light contact can fall between cell centres, so
these samples cannot prove clearance. Report fixtures as a program
problem because this path cannot check their clearance. The notes identify
the missing holder and sidewall checks. Under G96, bound the feed with
the peak spindle speed at the smallest radius on a straight move. Use
the speed cap for an axis crossing or an arc. After G96 ends, require
a fresh spindle speed S before the next feed per revolution.

**Why.** The point the operator touches off can differ from the centre of
the cutting edge. For example, a 0.8 mm nose at orientation 2 places the
centre 0.8 mm above the programmed face. Sweeping a circle at the programmed
point would cut 0.8 mm too deep. The tool definition must match the setup.
See [LinuxCNC Lathe User Information, sections 3 and 7.1](https://linuxcnc.org/docs/stable/html/lathe/lathe-user.html).

**Dialect limits.** Only the Tormach dialect reads G90 as absolute distance
and G94 as feed per minute. Refuse both in Fanuc System A. They can
specify [a turning cycle](https://haascnc.com/service/codes-settings.type=gcode.machine=lathe.value=G90.html)
and [a facing cycle](https://haascnc.com/service/codes-settings.type=gcode.machine=lathe.value=G94.html)
on lathes. Our `assets/posts/fanuc-lathe.cps` uses G98 and G99 for feed modes.
For Fanuc G32 on tapers up to 45°, convert the posted axial lead to path
speed by multiplying it by RPM and the ratio of path length to axial travel.

**Cycle limits.** Support monotone Type I profiles for G71 roughing and
G72 facing. Stop each pass where it meets the contour with the specified
allowances. Refuse pockets that need a change of direction. See
[Haas Lathe Operator's Manual, sections 7.1.31–7.1.32, G71 and G72 Type 1](https://www.haascnc.com/content/dam/haascnc/en/service/manual/operator/english---lathe-ngc---operator%27s-manual---2025.pdf#page=396)
for the direction limits. G70 can only finish a preceding contour, so
the following blocks cannot execute the contour a second time.

For Fanuc G76, support angled infeed on a straight thread and radial
infeed on a taper. The start shifts along the cut by the radial depth
times the tangent of half the included angle. The exit stays at the
programmed Z. Refuse nonzero run-out and the combination of angled
infeed and taper because their paths are unverified. See
[GSK988TA, section 2.20.4, Fig. 2-64 and execution steps 1–10](https://www.efamatic.co.za/wp-content/uploads/2018/03/GSK-988TA-TB-Manual-Efamatic.pdf#page=128).

For Tormach G76, support radial infeed and finish
at the programmed Z on the drive line. Refuse a nonzero Q because compound
infeed shifts each pass along Z. Require a fresh F when G94 and G95 change
the feed units. See [Tormach Programming - 15L, Threading Cycle and Feed Rate Mode](https://knowledgebase.tormach.com/15l/programming-15l).

**Alternatives and cost.** Reuse the existing stock engine without adding a
crate dependency. A separate NC engine would duplicate the tool profiles
and require its own playback checks. The field represents the swept thread
envelope in a plane through the spindle. Resolving the helical crest and
root would require spindle phase and a new sweep with its own accuracy
tests. The UI entry belongs to #2221.
