## #4714 - the Offset rings spiral is traced through the offsets between two levels

Decisions taken unattended by the issue worker (effort:max), 2026-11-29.
The maintainer can change them.

**What was decided**

1. **The seams are set from the wall ring down.** Before, each level's
   seam was the vertex nearest the seam of the level inside it, from the
   core out. On the wall ring (the guide's own points, few and far apart)
   the nearest vertex could be 10 mm and more from the last level's seam,
   so the first step of the last revolution cut across the band. That was
   the T break at load 0.25 (35.499, 4.502). Now the wall seam is the wall
   vertex nearest the level inside it, and each level's seam is its vertex
   nearest the seam of the level outside it.
2. **Each revolution is traced through the offsets between its two
   levels.** The band between two levels is split into offsets at most
   1/8 of the load width apart (at most 32). Each point of the outer level
   is traced inward from offset to offset by nearest points: this follows
   the clearance line of the distance to the walls. The revolution stands
   on that trace at the share of the arc length walked. With no offset
   between, this is the old blend exactly. Where the outer level has a
   thin arm that the inner level does not have (the T and the rectangle
   at low loads, the kite), one straight step from the foot on the inner
   level cut across the arm's wall; the trace does not.
3. **A small loop of a revolution is cut out** at its crossing (local loop
   removal), when the loop is at most the load width round. A longer loop
   stays, and the band check reads it (a break, named, as before).
4. **The break rule of #3933 stays.** A revolution that still leaves its
   band breaks the spiral, and the operation is incomplete with the named
   gap. The E pocket at load 0.15 still breaks (one break at
   (16.080, 30.000), where the middle arm leaves the spine). It is now the
   pin of the motion break test, in place of the T.
5. **The dog bone of the motion fixtures stays "rings one by one".** Its
   cutter-centre area is two pieces at the tool radius 4 (the neck is
   exactly the tool diameter). The fallback is named and the operation is
   complete. A spiral for each piece of the area is not in this change.
6. **When two lobes join only on the wall ring**, the last lobe's spiral
   links to the wall ring as before. A revolution from one lobe into the
   whole wall ring was tried: it crossed itself over the other lobe and
   was dropped.

**Readings** (2D Pocket on the kernel, tool radius 4, step 2, closed
pocket, Inside, loads 0.1 to 0.5 in steps of 0.05)

| Pocket | Before (58e0b9665) | After |
|---|---|---|
| T 60 x 50 | breaks at 0.1, 0.2, 0.25, 0.35, 0.5; fallback (leaves area) at 0.45 | spiral at each load |
| Kite 60 x 20 | breaks at 0.2, 0.3, 0.35, 0.4 | spiral at each load |
| Rectangle 60 x 30 | breaks at 0.1, 0.35, 0.5 | spiral at each load |
| Disc, square, L, triangle | spiral | spiral |
| U, plus, star, zigzag, trapezoid | (not read) | spiral at each load |
| E | (not read) | breaks at 0.15 only |
| Dog bone | rings one by one (two centre pieces) | the same |

**What was dropped**

- A dynamic-programming vertex match between two levels (shape blending
  by least work). It is monotone, but it costs the product of the two
  ring sizes for each revolution, and it does not keep a step inside a
  thin arm either.
- A rule that retries only the revolutions that fail with the offsets.
  One rule for each revolution is simpler to read and to review; with no
  offset between two levels the result is the old one.
- A spiral for each piece of a centre area of more than one piece (the
  dog bone). That is a new feature, not a break fix.

**Sources**: Held & Spielberger 2009, Computer-Aided Design 41(7) (the
spiral from consecutive offsets); Bieterman & Sandstrom 2003, J. Manuf.
Sci. Eng. 125(4) (iso-contour interpolation along the gradient of a
distance-like field); Choi & Park 1999, Computer-Aided Design 31(12)
(local loop removal of point-sequence offsets). No vendor material
consulted.
