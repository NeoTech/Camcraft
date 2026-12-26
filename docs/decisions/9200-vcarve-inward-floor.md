## #9200 - A V-Carve source must tell its outside

**Decided.** A V-Carve with a whole model as its source, or with the stock
over a part, is refused by name when a body that it reaches does not tell its
outside. The same holds for a pick on the stock that covers land of a part
(#9193). The test is `pick::winding::winding_of`: each body that is not
`Outward`. The refusal says what is wrong with the body, and the way out.

**Why.** The rules of #9097 and #9170 find an engraving by the faces that look
up. When the facets of the floor are wound inwards, the floor looks down. It
was not found, and the carve cut the finished land round the letter. The
import turns a body that is wound inwards as a whole. It does not repair a
body with some facets the wrong way.

**Which bodies are read.**

- The stock over a part: each body with a facet over Bottom of Part Z. A body
  that is wholly under Bottom is not cut, so it is not judged. When Bottom
  does not resolve, each body is judged.
- A whole model: each body with a facet that goes under Top of Part Z, also
  one that is wholly under Bottom. The outline of a whole model is made
  without the document, so Bottom is not known there, and the rule of the
  flat floor reads below Bottom too.
- A pick on the stock (#9193): when the picked area covers land of the part,
  each body with a facet over Bottom, as for the stock. When it covers no land
  (the edges of the engraving, the ground round raised letters), no body. The
  rules for such an area read the section, the flat floors and the slopes, and
  none of them reads which side of a facet is outside. So the edges of the
  engraving stay the way out that the refusal names.
- Each solid of a STEP file is read alone, as the section reads it (#917).
  Two solids that meet at one edge are two closed bodies. The floor of an
  engraving is in the same solid as its walls, so this does not hide it.

**The order.** The rule comes last. Where the flat floor, the closed hole or
the sloped face is found, those words stay: they say more.

**Dropped.** To read a flat floor on its two sides: a letter with a hidden
flat face, and the bottom of a model, then look like a floor too, and an
engraving with no flat floor is still missed. A repair of the winding in the
operation: nothing here changes the geometry of the user, and a guess that is
wrong cuts a finished face.

**What is refused now and carved before.**

- A model of only the letters with a mesh fault that does not touch its
  section: facets wound both ways, or an open shell (a letter with no bottom
  face). An open shell can be wrong as a whole, and nothing shows it.
- A mesh in which two facets divide the same edge in a different way (a
  T-vertex). There is no hole to see, but no facet pairs with its neighbour
  there, so the mesh reads as an open shell. A floor that is cut loose from
  its walls in this way, and wound inwards, reads the same. The two cannot be
  told apart by the edges, so both are refused.
- A part with a closed void: the shell of the void is wound inwards by right.
  For the stock, only a void that goes over Bottom counts. For a whole model,
  each void under Top counts, also one that the carve does not reach.

Two parts of a letter that meet only at one vertical edge, in a mesh with no
solids (an STL file), are no new refusal: the slicer refuses them already.

**Stamp.** The digest of a model does not read the winding, so an old path of
this kind stays Fresh. Each V-Carve without picks, and each one with a pick on
the stock, reads Stale one time (`stamp_9200`). A V-Carve with other picks
keeps its stamp.

**Cost to change.** Small: one function, `vcarve_op::winding::tells_outside`.
