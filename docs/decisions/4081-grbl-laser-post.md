## #4081 - Laser profile slice 3: a Grbl 1.1 laser-mode post, a laser machine template and its machine-mode row

**What was decided.**

- The first laser post is `Grbl 1.1 Laser` (`assets/posts/grbl-laser.cps`).
  It is in a new registry list, `posting::LASER_POSTS`. `post_serves` gives
  a laser cutter only the laser posts, and no mill or mill-turn gets one.
  `default_post_for(Kind::Laser)` is that post.
- The laser power and the pierce time go to the post as two stream PARAMs,
  `LaserPower` (percent of the source's maximum) and `LaserPierce`
  (seconds), before the first TOOL / SECTION record of a Laser Profile
  (`crates/app/src/posting_laser.rs`). Each other operation's stream is
  unchanged.
- The post refuses by name: a machine that is not declared `laser`, a
  stated rotary axis, a section with no `LaserPower` (a mill, plasma or
  waterjet path), a power outside (0, 100] or one that rounds to S0, a
  negative pierce time, a spindle rpm or surface speed, coolant, G41/G42,
  a cutting move that changes Z, an arc out of the XY plane, a canned
  cycle, and a cut outside the stated travel.
- The beam follows the motion kind. For each cut: a G0 to the pierce
  point; when a pierce time is set, `G1 F..`, `M3 S..` and `G4 P..` (a
  pierce at constant power); then `M4 S..` (dynamic power) for the cut
  moves; `M5` before the next rapid and at the end of each section and
  the program.
- The S value of full power is a post option, `maxPower` (default 1000,
  the Grbl default of `$30`). The header tells the operator to set
  `$32=1` and `$30` to that value.
- A shipped machine template, `Grbl laser cutter (template)`
  (`assets/machines/grbl-laser.mch`): X and Y only, no invented travel or
  rate, the post named. The machine-mode switch gets the row
  `Laser cutting`, which mounts that template.
- The generic posting refusal "laser posting is unavailable" is removed:
  the post-serves door now refuses each non-laser post by name.

**Why.** Grbl 1.1 is the most common open control of hobby and shop
diode / CO2 laser cutters, and its laser mode is documented in public
(the Grbl wiki pages "Grbl v1.1 Laser Mode", "Configuration" and
"Commands"). Behaviour only was used; no Grbl source (GPL) and no vendor
or CAM post text. The PARAM form keeps the power out of the shared CL
vocabulary: no other post sees it, and a laser post refuses a section
without it, so a milling path can never post as a laser cut.

**Inferred, not verified on a control.** The pierce sequence (G1 mode,
then M3 with a G4 dwell) assumes that Grbl in laser mode keeps the beam on
at constant power during a dwell in a feed motion mode. The wiki says
that the laser is on only in G1/G2/G3 and that M3 is constant power; it
does not state the dwell case in words. A user with a pierce time of 0
gets M4 only, which does not depend on this.

**Considered and dropped.**

- A beam-on / beam-off record in the CL stream: not needed, because each
  cutting move of a Laser Profile is lit and each rapid is beam-off travel
  (the sheet generator's cover law), and a laser-mode control reads the
  motion words the same way.
- M3 for the whole cut: M4 (dynamic power) scales power with the actual
  speed in corners, which the wiki recommends for cutting.
- A LinuxCNC / Ruida laser dialect: later posts can join `LASER_POSTS`.

**Cost to change later.** A new laser post is one registry row and one
script. A change of the PARAM names changes this post and its goldens
only.
