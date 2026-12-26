## #9200 - A V-Carve source must tell its outside

**Decided.** A V-Carve with a whole model as its source, or with the stock
over a part, is refused by name when a body that it reaches does not tell its
outside. The test is `pick::winding::winding_of`: each body that is not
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
- A whole model: each body with a facet that goes under Top of Part Z.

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
  face). An open shell can be wrong as a whole, and nothing shows it. Two
  parts of a letter that meet only at one vertical edge are no new refusal:
  the slicer refuses them already.
- A part with a closed void in it that the carve reaches: the shell of the
  void is wound inwards by right.

**Stamp.** The digest of a model does not read the winding, so an old path of
this kind stays Fresh. Each V-Carve without picks reads Stale one time
(`stamp_9200`).

**Cost to change.** Small: one function, `vcarve_op::winding::tells_outside`.
