## #6129 - Parallels in a built-in vise stand under the stock

Chosen: the fit reads the stock box in the vise's own frame on all three
axes. The pair is centred under the stock, along the jaws and along the
screw. Its outer faces are on the two sides of the stock that the jaws
clamp. With the jaws closed on the stock this is "against both jaws" (#789),
as before. The fit is refused by name when the stock is not between the
jaws: into a jaw by more than 0.001 mm, or fully beside the jaw width.

Why: before, the fit read only the height of the stock. The pair stood at
the middle of the jaw width and at half the jaw opening. A vise placed by
hand and turned 90 degrees about Z then put the steel off the part, and
through it where a drill passes.

Dropped:
- Move or turn the vise to the stock in the fit. `add_builtin_vise` with
  `fit_to_stock` and `set_vise` with `from_stock` do that. A parallels
  insert must not move the screw axis of a vise that the user placed.
- Keep the pair against both jaws when the jaws are open wider than the
  stock. One parallel then stands beside the part.
- Refuse a jaw opening that is wider than the stock. The pair under the
  stock is correct there, and such a project is accepted today.
