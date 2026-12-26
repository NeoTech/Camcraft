# The solid machine in the 3D pane of camcraft-sim (#9061)

The window drew the machine as its edges, over the picture of the stock. The
edges did not hide each other, so a real model was a tangle of lines.

## What is drawn

- The faces of the posed bodies, each with one light. The nearest face at a
  pixel hides the others.
- The shank and the holder of the tool, where its whole length is stated
  (#9060). They fill the room between the flute and the spindle nose.
- Three colours: the spindle side, the work side, and the tool. None means
  good or bad.

## The stock stays visible

The depth of a face is compared with the depth of the stock at the same pixel.
A face behind the stock is not drawn. A face before the stock is drawn as a
veil, one quarter of the light, so that the cut is seen through a column, a
door or the spindle.

Dropped: solid faces before the stock. The holder and the head then hide the
cut in most views, and the cut is what the pane is for.

## Where it is drawn

The tracer thread draws the faces after the ray march, in the same bands of
rows, on the processor. The march gives the distance along the ray, so the
face is measured along the same ray. The march and its result do not change:
the shade of the stock is the same with and without the machine.

Dropped: a GPU pass. The pane has none, and it would be a second picture that
must agree with the first.

## Limits

- At most 100 000 faces. A larger model is named, not drawn.
- "Fit view" fits the stock and "Fit machine" fits the machine and the stock.
- The picture is not a check. The `machine model` check judges the machine.
