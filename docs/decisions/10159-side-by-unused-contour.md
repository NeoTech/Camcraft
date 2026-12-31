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
6. The text names the ways out in the drawing and with the picks. For a 2D Contour and a Plasma Profile
   it does not offer a stated side: in a Plasma Profile the lead of a chain with a stated side can go
   through a contour that the job does not know
   (https://github.com/NeoTech/Camcraft/pull/9707#pullrequestreview-6566180687). A 2D Chamfer has no
   lead, so there two operations stay a way out.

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
- To ask when a whole drawing is two deep. A frame round parts without holes is then cut wrong with no
  word. But the same lines are a closed plate with holes, which the issue wants without a question.

**What this gives up.** Holes that are picked without their outline ask now. `main` had them right in
each drawing without a frame. The way out is one more pick. A whole drawing with
an island asks too. In 10,000 random drawings (`side_judge.rs`), of the jobs in a drawing with no frame
and no double line that `main` had right, these ask now: each job of holes alone (2430 of 2430), 1626
of 2655 of one contour, 1747 of 2474 of some contours, and 1699 of 2655 of the whole drawing. Each job
that picks all of the part (2655) is cut as before. Two frames, which turn each side twice, ask too.

**Known limits.** This closes the first two of `9675-broken-outline-far-and-lost.md`. What stays: the
two circles, and the whole drawing with a frame round parts without holes, as above. A frame that is
picked is an outline that the job cuts. An outline that is only a `HATCH` is not in the drawing (#10168).

**Cost to change later.** Small. The rule is `turned` in `sketch_chains/turned.rs`, with the 0.5 mm.
Its use and its text are in `operation/dxf_sides.rs`, the ways out in `operation/dxf_way_out.rs`.
