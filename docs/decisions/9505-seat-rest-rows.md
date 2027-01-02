## #9505 - the small grip is read at the face of the steel (PR 1)

**Decided.**

- The word of `main` stays. Its reading in the film runs first and is not changed.
  Each new reading is asked only where all before it say nothing, and can only add
  a `fixture_grip_small` word. So no word of `main` goes away (coordinator,
  comment 8295669405, after the early read 8295639555).
- A jaw contact with no word: the flat part is read from the width at 0.000125,
  0.0005, 0.002 and 0.008 mm behind the outermost point (`seat_check_face.rs`), so
  a bevel and a rounded corner are taken off. A contact up to 2.0 mm in the film is
  looked at.
- A contact with no flat says nothing only when it is a line and a round of 1.0 mm
  stands in the same wall: between the two traced sides, no step between it and the
  contact, and joined to the outermost point through stock. A body across air, or
  behind a rib that stands out, does not count. The round reaches no deeper than
  1.5 mm behind the outermost point, as far as the sides are traced, and not past
  an inward corner, where a rib runs into a body (PR 2a). A length of `main` on a
  top at a small angle, which can be too large (thread 5118156907), stays: the
  added reading of a top says the width across.
- The jaws of a plain vise are read over the height too. Not where the jaws have a
  dovetail lip, and not where the thin floor word already names the steel.
- A chuck that has enough in its strip is looked at again at the face: what is
  within 0.025 mm of the outermost stock, and within half of that. With more
  than 1.0 mm at 0.025 mm there is no word; else it says the smaller of the two.
  0.025 mm, not the film of 0.02 mm: the flats of a star bar model stand 0.021 mm
  apart, and half the depth alone would warn of a bar that its lobes hold.
- A top whose two shadows are both over 1.0 mm is looked over for a round of
  1.0 mm. With none in it, the middle thickness of the contact is judged in that
  direction.

**Dropped.** To let the new reading take a word of `main` away where it finds a
wide body: a lying round model (rows 1A, 1B of comment 8285901194) keeps its
needless word. The early read showed four ways in which a better length estimate
hid a true small grip.

**Limits, named.** In each case the check says what `main` says.

1. A flat with a bevel of 30 degrees or less at each side, each about as wide as
   the flat, is a round of 12 facets. Silent.
2. A rounded leg can read 0.105 mm under its flat, or be silent, where the corner
   is a polygon that runs into a flank of 45 degrees.
3. A contact over 2.0 mm in the film is not looked at: a flat of 0.15 mm on bevels
   of 0.10 over 5.0 mm, or of 0.50 mm with fillets of 15 mm, is silent.
4. A low sloped rib with a step of 0.001 mm or less left can be silent.
5. A chuck: a fillet or a chamfer of a few degrees after a short grip can be
   silent.
6. A narrow lug between the places that the height is read at, and a drafted wall
   with a chamfer, can be silent.
7. A top: a contact whose box is over 10,000 mm2 is not looked over for a thin
   part (PR 2a; PR 1 measured the whole foot). A thin part under 0.2 mm can fall
   between the places.
8. A top can warn without need for a round post of about 1.001 to 1.039 mm on a
   wide block. This is an estimate, not checked.
9. A cut stock: a leg under one cell (0.625 mm) is lost before the seat check
   (its own issue); a contact under 0.03125 mm alone is "not known"; ribs that no
   column joins count as scrap; a thin contact at an angle on a top is read in two
   directions only and can be silent.
10. A needless word can come for a round model under 12 facets or under 2 mm, a
    narrow oval, or an edge under 30 degrees. Also for a face that is turned by a
   small angle and touches with its corner, on a wall a little over 1.0 mm.
   Of the 15 needless words that the random set of 8301770621 keeps: 4 are lying
   bars and 6 such corners (this limit), 4 are limit 13 and 1 is limit 14. No
   one narrow reading repairs them that cannot also hide a true small grip. The
   lying round model is a row of PR 2b.
11. A shank that is less than 0.025 mm thinner (radius) than its collar counts as
    held.
12. A flat of 1.0 to 1.005 mm with round corners or steep bevels can be said as a
    little under 1.0 mm. Above that it is read again close to the face.
13. The foot edge of a 60 degree dovetail that the jaws hold 1.02 to 1.26 mm high
    says a small grip. The contact is an edge; the word stays.
14. A lip that stands 0.001 mm proud beside the jaw can give a needless word on
    the flat behind it. The word stays.

**PR 2a (only adds words, and time).**

- Plain soft jaws with no nest, and the blocks of a mod vise, are read as the jaws
  of a vise, where each side touches (`seat_check_holders.rs`). A mod vise block
  counts only with a block against it; of those that push one way the best counts,
  and the worst of all of them is said. A stop at a side hushes nothing.
- A length on a top is read only on the foot of what carries (review 6589141494).
- Only a holder that really holds the stock hushes the small grip of other steel:
  upright, with the stock, and with no hold of its own (a vise, a chuck, a mod vise
  with blocks against each other).
- A vise beside a longer pair of parallels has no new code: where the
  columns see the stock, the height reading of PR 1 is expected to say the sliver.
  The pin checks it.
- A block, plate or pair that no column sees stock over is read on the material
  itself (`seat_check_sliver.rs`). It adds the word only: what carries the part
  does not change. A top at the same height that carries the part hushes it.
  A holder, and steel in a vise, is not read there, as for who carries the part.
- A top whose foot is over 10,000 mm2 is looked over in the box of the contact:
  from the surface of an uncut stock, else from its columns, a cell wider.
- A place on a top that is over 1.0 mm to all sides is trusted only when a fine
  look round it finds the round of 1.0 mm.
- A traced side of a thin part ends at an inward corner, and the round behind it
  reaches no deeper than 1.5 mm.
- Time: the facets of the stock near a steel are indexed, and the surface at a
  jaw is looked up one time. Measured on the other host: no job over 10 s; a
  round bar of 200,000 facets in a vise stays 1.70 times `main` (under load).

**Limits of PR 2a.**

- A nest holds by its walls and says no small grip. A plain jaw across from it
  says its own.
- A rib that joins its body by a fillet of about 0.4 mm radius or more can have no
  inward corner that is seen, and stay silent. This is an estimate, not checked.
- A vise that the columns see no stock in (the film of a cut stock drops a sliver
  under one cell) says no small grip.
- Beside a vise or a chuck that holds the part, mod vise blocks say nothing, also
  where that holder has a small grip of its own.
- A mod vise block with no block within about 11 degrees of opposite to it says no
  small grip: two blocks at a wedge, and three at 120 degrees, are silent.
- Of two pairs that cross, a small side of one is said, also where the other pair
  holds well.
- A top that touches in a line only counts as held, and hushes a small one at the
  same height, as on `main`.
- A holder that stands at the stock with no hold of its own is taken to hold it;
  whether it is tightened is not known.

- A corner of two walls of about 0.82 to 1.0 mm is silent: a round of 1.0 mm is taken
  to fit in it, though below about 0.86 mm it does not by plane geometry (why is not
  confirmed). The plan named 0.9 mm as a case that says its width; the rule does not.
- A sliver of a cut stock that `Held::spans_at` leaves out with the loose pieces is
  silent on a top too. A block under a sliver of a stock with no surface says it
  where the lattice finds the contact; under 0.03125 mm it can be silent.
- A contact on a wide cut top that is narrower than a column, beside what the
  columns see, can be outside the box that is looked over.

**Cost to change later.** Small: the constants are in `seat_check_face.rs`,
`seat_check_scan.rs` and `seat_check_region.rs`.
