## #10159 - Auto gives no side that a contour round the chain can turn round

**Decision.** `Side::Auto` of a closed DXF or SVG chain is the depth of its nesting. One contour
more round it turns the side. The lines do not say if a contour is an outline or a sheet frame, so
the job must say it. There is one rule, for 2D Contour, 2D Chamfer, Plasma Profile and Laser Profile:
Auto gives a side only when the job states each contour round the chain, and each of them is there
one time. If not, the job asks, and the text names the contour, its layer and its size.

1. **Stated** is a pick of the chain or of its layer. A contour round the chain that is not picked
   makes the chain unsure. This is a frame that nobody cuts, and also a plate round holes that are
   picked alone: the two are the same lines.
2. **One time**: a contour lies on the one round it when the area between the two is at most 0.5 mm
   times the length of the outer one, so when their mean distance is 0.5 mm or less. Then each
   contour in the pair, and the inner one of it, is unsure, also with each contour picked.
3. **The whole drawing** states no contour by itself. Contours that stand in each other three deep
   can be a part with an island, or a frame round a part with holes. Each of them but the outermost
   asks. Two deep, a plate with holes, is cut as before.
4. A stated side is cut as before. A job that asks now has one more entry in its stamp, so its old
   program reads Stale. Each other job keeps its stamp.
5. The rows of the page and the side arrows of a chamfer show no side where the job asks. So a DXF
   hole that is picked alone has no arrow. `list_features` has no job, so it says only the case of the
   double contour.
6. A job that cuts only the holes asks for the side one time. This is decided in
   https://github.com/NeoTech/Camcraft/pull/10377#issuecomment-8258468063 and recorded in
   https://github.com/NeoTech/Camcraft/pull/10377#issuecomment-8258618795, and so is its condition: the
   text gives the answer in one step. "CamCraft cannot know if these contours are holes or parts. [...] If
   all of them are holes, set Side to Inside. If all of them are parts or islands, set Side to Outside." It
   does not say to pick the outline too, because the outline is then cut. What is safe is not the same in
   each operation, see also 7:
   - **2D Contour** keeps clear of each closed contour of the drawing (#10214), and a **2D Chamfer** has no
     lead. Their text is the one above, with two operations when there are both.
   - **Plasma Profile** has a side for each chain only, so the text names Per-chain overrides. The torch
     keeps clear only of the contours that are picked with it
     (https://github.com/NeoTech/Camcraft/pull/9707#pullrequestreview-6566180687). With the holes alone
     it goes through an island in a hole. So the text says to pick the island too, with Outside, and to
     look at each lead beside a contour that is not picked.
   - **Laser Profile** has no side at all. The text says so. It says to pick each contour of a part round
     them, that the holes alone cannot be cut there, and to take a frame out of the drawing. It does not say
     any more "if they are parts, take each contour round them out": with an island and its window picked,
     the window is then an outline, and it is cut on its outside.
7. A text names a side only when that side can be right for each contour that the operation cuts. One Side of an
   operation goes to all of them. With plate 1 picked whole and only the hole of plate 2, the hole asked, and
   "set Side to Inside" cut plate 1 on its inside
   (https://github.com/NeoTech/Camcraft/pull/10377#issuecomment-8294904664). The law that gives the side
   decides this too: a contour with a sure side stays on Auto, in an operation of its own, and those that ask
   are parted by their depth in the drawing, odd and even. With one group only, the text is the one of 6. With more,
   it lists what goes into which operation, and the person says "holes" or "parts" for each group.
   A hole and a part can have the same depth, so a group with both gets two operations. A chain with
   its own side in the rows needs no operation: the Side does not change it. An open line stays on Auto, because
   it refuses each other Side. Plasma Profile names the chains that ask, and no other one.
8. The Stale reason of an old program is the text that a new generation gives, for each unsure Auto side
   of a drawing, also beside an open contour (#9675). The post adds it to its own line.
9. An operation tells one reason, and the order is the same in the four operations: contours that cross,
   a contour that is not closed (#9675), an outline that is only a `HATCH` (#10168), then a contour
   that is drawn twice or a whole drawing, and last the question for the side. It is the order over all
   contours and all drawings of the operation, and not of one contour. A stated side ends each question,
   so "set Side to Inside" for one hole hid a gap, a `HATCH` or a crossing at another one, and the job
   posted (https://github.com/NeoTech/Camcraft/pull/10377#issuecomment-8279308386). Decided in
   https://github.com/NeoTech/Camcraft/pull/10377#issuecomment-8279123694. A fault of the drawing at a
   contour that has its own side in the chain rows is told too, while another contour asks. When no contour
   asks, nothing changes: a stated side is cut as before.
10. The text for a whole drawing stays: there the answer is in the drawing or in the picks. The text for two
   contours on each other has two answers, because the lines do not say which it is. For an outline that is
   drawn twice: take one out. For the two edges of a thin part: leave both, and state Outside for the outer one
   and Inside for the inner one. Without one edge, a thin ring is cut as a disc
   (https://github.com/NeoTech/Camcraft/pull/10377#pullrequestreview-6587562345). A Laser Profile has no side to
   state, so it cannot cut such a part now, and `main` cut it. The rule of 0.5 mm stays.

**Why.** A plate in a closed frame was cut 2 mm too small with its holes 2 mm too large, on `main`
and after #9675, with no word. A Laser Profile did it too, for the holes alone, for the holes and an
island, and for the whole profile (https://github.com/NeoTech/Camcraft/issues/10159#issuecomment-8222926385).
Its check `same_sides` compares the picks with the drawing, and both are turned.

**Dropped.**

- To read a frame from its shape, its layer name or its size. A plate in a frame and a plate with a
  window are the same lines. A guess that is right most times is wrong with no word at the others.
- To ask only when the frame is on a layer that the job does not use. Holes on their own layer are
  the usual drawing, so the layer says nothing.
- To ask for two circles with one centre (a counterbore). Rings that are nested in the window of a
  larger ring, to save sheet, are the same circles, and all are picked. The issue wants those to
  stay without a question, and a Laser Profile would have no way out for them.
- To offer a warning in place of the question. The decision above takes the safe answer first; a softer
  one is one switch later.
- To give a Laser Profile a side for each ring. It is a new setting, and not this repair.
- To ask when a whole drawing is two deep. A frame round parts without holes is then cut wrong with no
  word. But the same lines are a closed plate with holes, which the issue wants without a question.
- To offer a side for each chain row in a 2D Contour. Two operations are the same answer in a 2D Chamfer, which
  has no rows, and the test follows one text for the two.
- To read which contours are holes when two groups ask. The depth parts them, but a frame can turn either one.

**What this gives up.** Holes that are picked without their outline ask now. `main` had them right in
each drawing without a frame. The way out is one setting. A Laser Profile refused them on `main` too. A
whole drawing with an island asks too. In 10,000 random drawings (`side_judge.rs`), of the jobs in a drawing with no frame
and no double line that `main` had right, these ask now: each job of holes alone (2430 of 2430), 1626
of 2655 of one contour, 1747 of 2474 of some contours, and 1699 of 2655 of the whole drawing. Each job
that picks all of the part (2655) is cut as before. Two frames, which turn each side twice, ask too.

**Known limits.** This closes the first two of `9675-broken-outline-far-and-lost.md`. What stays: the
two circles, and the whole drawing with a frame round parts without holes, as above. A frame that is
picked is an outline that the job cuts. An outline that is only a `HATCH` has its own
rule (#10168). An outline and its holes in two drawings of one operation: each drawing has its own
nesting, so the holes are cut on their outside with no question, here and on `main` (#10512). A side that the
person states is cut as it is stated, also when the picks stand in each other and need two sides: `main` does
the same, and this change does not touch it (#10518).

Limits with numbers, from https://github.com/NeoTech/Camcraft/pull/10377#issuecomment-8279305965 (by
reading and arithmetic there; recorded here by
https://github.com/NeoTech/Camcraft/pull/10377#issuecomment-8279411515):

- **0.5 mm:** a second outline with a mean distance above 0.5 mm is a contour of its own, so it turns the sides
  with no word: a copy 0.55 mm outside of a 120 x 80 mm plate, or a 0.05 mm copy whose corners have a radius of 16 mm.
- **Dashes:** the line type is not read, so a closed dashed circle of radius 20 mm round a hole of radius 8 mm is a
  contour. An outline in separate dashes that are not longer than the join tolerance, with larger gaps, is not seen.

**Cost to change later.** Small. The rule is `turned` in `sketch_chains/turned.rs`, with the 0.5 mm.
Its use, its text and the order of the reasons are in `operation/dxf_sides.rs`, the ways out in `operation/dxf_way_out.rs`,
and the answer for all contours of an operation in `operation/dxf_answer.rs`.
