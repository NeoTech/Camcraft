## #3331 - Turning start and exit points, slice 3: the blade kinds

**Decided.** Groove Rough and Groove Finish take a start and an exit pick.
The capability is `PickCapability::Meridian`, as for the nose kinds. Each
arm calls a new law, `turning::with_blade_picks`
(`crates/motion/src/turning/start_exit_blade.rs`), after its kernel. The
law reads:

- Groove Rough: the blade width, its `stock_to_leave`, the kind's tolerance.
- Groove Finish: the blade width, no stock to leave, the kind's tolerance.

The blade law has these tests, each refused by name:

- The pick is in air: outside the bar radius, or past the free end of the
  bar by half the blade width.
- The rapid to and from the pick does not cross that bar.
- The feed between the pick and the cut is tested as a band: all stations
  that the blade covers on the move, grown by half the width on each side.
  The part in that band, with the stock to leave, stays under the tip.
  Thus the two side faces of the blade are tested against the groove walls.
- That feed comes down onto the cut (and leaves it) along the length of
  the blade: the pick stands outward of the cut by a climb of about 6
  degrees or more. The blade is not dragged sideways along a floor.

**Why.** The nose law of slice 1 tests one circle at the middle of the tool.
A blade has a width, so a slanted move can take a side face through a
groove wall while the middle stays clear. The band test is the same boxcar
reading that the groove verdict uses (`revolve::span_max`), so the pick law
and the verdict agree. The shared `Bar` of slice 1 gets one constructor
(`Bar::grown`) with the growth in radius and in station given apart, and
its refusal names the growth.

**Dropped.**

- A pick on a blade path with an arc: refused by name. The band test
  reads straight moves only.
- Moving a bad pick to the nearest legal place: refused instead, as each
  pick law does.
- Part, Form Turning and Boring Turning keep the "owed" row (`PICK_OWED`).
  Part has the parting law; Form Turning has a form profile; Boring Turning
  approaches from inside the bore. Each needs its own law (later slices).

**Cost to change.** Small. Each arm has one call; the capability is one
row in `KindInfo::pick`; the law is one file.

### Rework after the review of `505b4ec18`

**Decided.** Three more tests, each refused by name:

- Where the feed between the pick and the cut is inside the bar (the
  stock, or the part when no stock is set), the blade's band stays in the
  groove window: the kind's top and bottom Z. The law now reads that
  window from the arm (`BladePickLaw::window`). `Bar::inside` gives the
  stretch of a move inside the bar; `Bar::crossed` reads it.
- A pick needs a gap of the tolerance over the bar's radius: the bar of
  the blade law is grown by the tolerance in radius, not by 0.
- A pick with a negative X stands on the far side of the axis. It is
  refused, not folded over to the near side.

**Why.** The band test read the part only. On a bar wider than the part,
the first plunge of a rough starts in the stock, and a slanted feed took a
side of the blade through stock outside the groove (the review's probe).
Inside the window the material is cut anyway, so a feed that stays in the
window removes nothing that the program keeps.

**Dropped.**

- A stock profile in the band test (the stock as it is after each pass):
  the bar is a cylinder, and the window rule is stricter and simpler.
- A slack wider than the tolerance on the window, or a gap larger than the
  tolerance: the review asked for "at least the tolerance".

## Rework 2 after the review of `2d27c76c9`

**Decided.** The start feed runs before the blade has cut. Where the
blade's band on it is in the stock (its silhouette; the part when no stock
is set), the feed travels along the axis by no more than the tolerance:
the slant stays in air. The feed is read in pieces of at most the
tolerance along the axis, each with its whole band and its lowest tip, so
a contact is never missed; the last tolerance of axial travel is not
read. A pick with a Y beyond the tolerance (out of the lathe's Z, X
plane) is refused like a negative X, never folded over. Pins for the low
side of the window and the exit rapid; each of the four checks was
switched off once and its pin went red.

**Why.** The window rule alone let a wide window carry a long side cut
(the review's probe: about 17 mm along the axis at 1 to 2 mm depth). The
part as the material without a stock keeps the slanted finish pick inside
the groove (already cut, in air) valid.

**Dropped.**

- A smaller `RISE` or a steeper climb: any slant still drags through a
  bar wide enough, so the angle alone cannot close it.
- The same test on the exit feed: at the exit the window is cut, and the
  window rule already holds the band out of the stock outside it.
- Refusing every slanted pick: a slant in air is a plain approach.
- A test of the pick's world point against the laid move: the frame's
  radial direction is not world X, so it refused each pick; an axis off
  the origin stays as the review's NIT left it.
