## #4686 - Rotary Parallel half B reads the Bottom at the real contact

**What was decided.** `over_bottom` holds half B to the Bottom by the height
of the model point nearest the ball centre (`rotary/contact.rs`,
`Contact::height`). On a round bar that point is the radial foot, as before.
On a flat that faces down it stands one ball radius over the centre. On a
wall it stands at the height of the centre. A ball wholly over the Bottom is
kept, and a ball wholly under it is dropped, without a model read. Where no
facet stands within the reach of the centre (ball radius plus the larger of
4 x tolerance and 5 % of the radius), the old radial reading stays.

**Why.** The radial reading is correct only on a round bar. On a flat at the
Bottom it put the contact under the Bottom, so the passes on the flat were
dropped and the flat stayed uncut (the issue). On a wall it put the contact
over the Bottom, so a pass that touches the wall only under the Bottom was
kept. One rule, the nearest model point, closes the two cases and each
surface between them. It is the same reading that the reach notes
(`gaps::unreached`) already use for the surface.

**Read along the pass (#4866 review).** The contact can change more than
once along one chord: two ends on flats at the Bottom, a wall under the
Bottom between them. `over_bottom` reads the contact every
`sqrt(reach^2 - r^2)` along each chord (`Contact::step`). A chord with more
than one change is cut into its kept pieces. The cap of the readings for one
chord rises from 4 096 to 65 536, so a real chord is never read at a coarser
step. Dropped: reading at the two ends only (the defect), and a fixed step
such as the pass spacing (it does not follow the reach).

**Prove each kept stretch (#4866 review, round 2).** The step alone proves
nothing: a nearer flat can hide a short wall at each sample (a wall 0.3 mm
wide between two samples 1.54 mm apart). So each kept stretch between two
samples is also proved whole. `Contact::clear` clips each facet to the part
under the Bottom and takes the exact segment to triangle distance
(`finishing3d::seg_tri`, Ericson 5.1) from the stretch of ball centres. A
part within one ball radius means that the swept ball touches the model
under the Bottom. Such a stretch keeps only its clear ends, found by
bisection: a clear stretch from a kept end only grows until the ball meets
the obstacle. The slack over the radius is 1e-9 mm. Dropped:
- A finer fixed step. No finite step closes the case: the wall can be
  narrower than any step.
- Drop each centre whose ball comes within `r + e` of a point under the
  Bottom, with a step of `e`. A point one tolerance under a touch at the
  Bottom stands only `r + tol^2 / 2r` away, so any useful `e` drops passes
  that the Bottom permits (the wall pin at Bottom -12 goes red).
- A Lipschitz bound on the difference of the two nearest distances. Along
  a pass parallel to a wall the difference stays near zero, so the bound
  refines the pass to micrometres without a decision.

**Considered and dropped.**
- Keep each pass whose ball top is at the Bottom or over it. This keeps the
  flat, but it also keeps passes that cut up to one ball radius under the
  Bottom on a round bar.
- Patch the radial formula for a horizontal flat only. This fixes the one
  input of the issue and not a slanted flat or a wall.
- A search of all facets for each reading. The cost grows with facets x
  chords. A grid over x and y (at most 64 x 64 cells, at most 4 000 000
  facet references, coarser when a soup of large facets needs more) bounds
  the cost.
- Of two points equally near, the lower. The higher one is taken: a ball in
  a corner that touches a surface at the Bottom still cuts that surface.

**Cost to change later.** The reading is one function behind `over_bottom`.
A different rule changes `Contact::height` or the fallback closure only. A
path over a part that is not round can change where half B stops at the
Bottom; no recorded program in the repository changed.
