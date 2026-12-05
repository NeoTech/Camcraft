## #5572 - A planar chord certificate also tries the chord with its ends on the region's micron lattice

**What was decided.** `Cert::Region::chord_ok` (the certificate of the
planar link and descent chords) now calls `chord_clears_on_lattice`. It
accepts a chord when `chord_clears` accepts it as built, or when
`chord_clears` accepts it with both ends snapped by `cl::lattice`, the
micron lattice that `geo2d` quantizes every region vertex to.

**Why.** The cutter-centre area of a Circular is a disk polygon that
`Region::new` puts on the micron lattice. The rings stay exact. With a
centre up to half a micron off the lattice, the outer ring start lay
0.5 µm (at most half a lattice diagonal, 0.71 µm) outside that polygon.
The ring link failed the chord proof, the tool lifted, and the re-entry
plunged in place of the requested ramp. A point built on the same
expression as a polygon vertex snaps to exactly that vertex, so the
snapped chord compares like with like. The tolerance is the region's own
resolution (`cl::lattice`, the CL contract), not a new epsilon.

**Safety.** The test only adds acceptance, and only for a chord whose
ends move by at most 0.71 µm to lie on the region. The region itself is
only true to that lattice. A chord that leaves the area by more than the
lattice still fails both tests (the existing blocked-link tests and
`a_blocked_off_grid_circular_ring_link_still_lifts` stay unchanged).

**Considered and dropped.**
- Use `Cert::RingDisk` (the analytic disk, 1e-7 slack) for the flat
  Circular. Dropped: it also changes the helix centre and the dive point
  of every flat Circular (`descent.rs`, `descent_dive.rs`,
  `circular_helix.rs`), which moves output that is not wrong.
- Snap only (no exact try). Dropped: an exact point on a slanted lattice
  edge can snap to a lattice point just outside it, so chords accepted
  today could be refused.
- Widen `BOUNDARY_TOL` in `on_boundary`. Dropped: an end outside the
  polygon then also makes a proper crossing of the boundary edge near it,
  and the constant is shared by the boundary tests of all generators.

**Cost to change later.** One function in
`crates/motion/src/machining2d/chord_clear.rs` and its one call in
`levels.rs`.

**Moved readings.** The quick gate found one: the #3747 pin
`pass_start_levels::ring_links::lift_reason_is_named`, start Outside.
On main that plan lifts 26 times (10 "would cross a cut", 1 "would leave
the area", 15 "would hit a fixture", the first of those at
(-33.087, 29.000), far from the clamp). With the fix it lifts once, beside
the clamp, because that link would cross a cut planned on its plane. A
probe measured the nearest straight move to the clamp on both heads: 4.520
mm (tool radius 4 + clearance 0.5), the same. The pin now asks for the
fixture note from Inside only (unchanged there: 4 fixture lifts), and from
both starts for no lift that leaves the area.
