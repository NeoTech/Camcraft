## #8387 - a strap clamp that does not press on the stock is named

This entry is for point 4 of the issue only.

**What was decided.**

1. The seat check reads the clamped face (the underside of the strap, from the
   toe to the heel block) against the material under it. The highest point of
   the stock there is the contact. Less than 0.02 mm is a touch, and a touch is
   quiet. This is the same limit as for each other seat.
2. Air under the strap holds the post when nothing else is shown to hold the
   stock. It is a warning when a vise, a chuck or a mod vise has the stock,
   when a different strap clamp presses on it, or when an imported fixture is
   at it. A warning also names a fixture that the strap presses on in place of
   the stock.
3. Stock in the strap holds the post in each case, with the depth. For a stock
   that no operation cut, the hold of before stays, and the depth is added to
   its line.
4. A clamp with no stock under its strap is a warning with the distance. It is
   a note when a vise, a chuck or a mod vise has the stock. It is quiet when it
   presses on a fixture: it holds that fixture.
5. A tilted clamp, and a stock that is read to a grid cell only and leaves the
   answer open, are warnings. A stock that is not known names the clamp as it
   names a vise.
6. A clamp that is drawn with another shape than its sizes make is a warning.
   An old project can keep the sizes beside an import over the clamp (#9682),
   and the sizes say nothing of that shape. Such a clamp does not count as one
   that presses.
7. No command seats a clamp again. The text gives the clamp height that
   touches.

**Why.** A clamp that does not press leaves the part loose in front of a
running tool. That is unsafe, so it must not pass silently (Prime Directive).
The rule for the level is that of a plate under the part: a low plate holds the
post when nothing carries the part, and it is a warning when another carrier
touches. A plate under the part does not make the hold of a clamp a warning: a
plate carries the part, and it does not hold it down.

**Considered and dropped.**

- A warning in each case. A stock that got 2 mm lower would then post with no
  clamp on it.
- A hold for each loose clamp. A clamp that waits beside a vise is usual.
- A hold for a clamp beside the stock. The document does not know what that
  clamp is for.
- A command that sets the clamp height. The user can also want to move the
  clamp, and the issue asks for the name and the distance only.

**Known limits.** A strap on a sloped face touches at the high end of it: that
is quiet. If the foot of the clamp stands on something is not read (#8329).
A stock in a setup that has none is not judged (#8944).

**Cost to change.** The levels are in one function of
`crates/app/src/seat_check_clamp.rs`. The kind `fixture_clamp_loose` is an
answer to clients: a new name for it is a change for them.
