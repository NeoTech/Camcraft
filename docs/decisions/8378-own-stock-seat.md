## #8378 - Workholding is judged against a setup's own stock too

This replaces point 11 of `8305-carried-seat.md` ("A setup with its own stock is not changed").

**Decided:**

1. **The rule of #8305 also judges a setup that starts from its own stock** (`seat_check_own`). A fixture is fitted
   to that stock one time and does not follow a change of it. The fixture check then reads steel in the wrong place,
   and a cut into the real jaws posts. A measured gap or overlap over 0.02 mm holds the post by name. *Dropped:* a
   warning, because the program is unsafe then. *Dropped:* to move the fixture with the stock, because nothing moves
   by itself (point 10 of #8305). *Cost to change:* one module.
2. **A document that declares no setup is judged too.** It has one stock and one set of fixtures, and the
   reproduction of the issue is such a document. Its setup name is empty, and the message names no setup.
3. **What cannot be judged is a warning at an own stock, not a hold**: a tilted fixture, a stock that cannot be
   read, or a check for steel in the stock that spent its work budget. Nothing was measured there, and such
   jobs posted before.
4. **An imported or drawn fixture gets no new line** at an own stock. Nobody knows its seat, and each job with an
   imported vise would get a warning that does not depend on a change of the stock. **Limit:** such a fixture that
   did not follow its stock is not found.
5. **The warnings on fixtures under each other stay out** at an own stock. The gap between two fixtures is #8329.
   A gap from the stock to a lower fixture under it is a warning, up to 10 mm. A larger one has other steel between,
   as a plate under an imported vise has, and gives no word.
6. **A bar that runs on through the bore of a chuck has no wrong seat.** Its end stands under the seat on purpose.
   The grip is judged as before. A gap over the seat holds the post.
7. **The way out is the same**: "Seat on the stock" (`SeatFixture`, MCP `seat_fixture`), one undo step, or the word
   that the part hangs in the jaws.
8. **A model stock is judged at its own surface, to 0.02 mm.** A model that is open, or whose facets share no corners
   at the seams, has no exact body, and its grid can be 0.6 mm wide. Its facets are still known, so no face is read
   from the grid. *Dropped:* a second look at the grid that holds the post, because a side face is known there to half
   a cell only, and a correct vise would be held. **Limit:** only one piece of an open model in more pieces is held, and
   its faces are those of the grid. A distance under one cell is a warning there, with its number.
9. **A stock that nothing holds is held at each fixture that lost it** (`seat_check_beside`): it moved out of the only
   vise, or off the only block. The message has the distance seen from above. "Seat on the stock" refuses there by
   name, because the document does not say where the user wants the vise. *Dropped:* to move the vise to the stock in X
   and Y. A vise beside another fixture that has the stock stays a spare one and is not held. An imported fixture,
   a strap clamp or a plate that is not level that touches the stock can have it, and so can a step block under it:
   then it is a warning, not a hold. **Limit:** a
   block that only touches the stock is taken as a stop and gets no word.
   **A fixture has the stock only where the stock is measured at it.** A tilted vise, chuck or mod vise plate is not
   judged, so it counts only where its box touches the stock. *Dropped:* to count each tilted one, because one that
   stands far away then took the hold from the vise that lost the stock.
   A chuck with no stock in its jaws, or a plate whose mod vise blocks all stand beside the stock, carries nothing
   either, whatever its own finding is: a measured gap over the only block still holds the post.
10. **The jaws are measured where they stand, also when the fixture cannot be fitted again.** No stock in the jaws of a
   chuck, or a measured gap or overlap at a jaw, holds the post, and the message says why it cannot be seated. The
   grip is read at the height of the jaws, not at the end of a bar that runs on through the bore. Of an inside grip only
   this is judged: the work stands round its axis, at the height of its jaws. A pair of mod vise blocks that both stand
   beside the stock holds the post, unless a vise or a chuck has the stock. An imported fixture that can hold it makes
   that a warning. This rule is also used at a stock that is taken over. At the setup's own
   stock a chuck with no stock in its jaws is a spare one, and a note, when another fixture has the stock; the order of
   the fixtures changes nothing. At a stock that is taken over it keeps its hold. *Dropped:* a warning when the chuck cannot be
   closed on the stock, because the gap is known. **Limit:** a chuck holds round stock only in this program. A
   rectangular block in a 4-jaw chuck with separate jaws must be shown with an imported fixture.

11. **A bar in the bore is measured at its shoulder.** The end of a bar that runs on through the bore says nothing about
   the seat. What is wider than the bore cannot go in, so the lowest such height is what comes to the seat, and a gap
   there holds the post. Only where nothing wider than the bore stands up to the top of the jaws is there no gap to
   measure. *Dropped:* to take the gap as 0 when the end fits the bore, because a shouldered billet that was lifted then
   posted.

12. **The contact rule of `8461-seat-check-followup.md` stays at a stock that is taken over.** There, a vise with nothing in
   it is seated under the part by "Seat on the stock". At the setup's own stock decision 9 stays: the stock moved away
   from the vise, and the program does not say which of the two is in the wrong place.

**Known limit of the fit, not changed here:** the program fits a self-centering vise to the box round a round bar that
lies. This check reads the bar, so it holds the post after that fit (a bar of 40 mm in the 75 mm vise: "a jaw stands
1.680 mm off the stock"). The hold is correct, and "Seat on the stock" closes the jaws on the bar.

**Known limit on a lathe:** a chuck on a lathe is judged by the same rule. A bar that the jaws hold with a gap to the
chuck's face is usual there, and it holds the post until the user says one time that it hangs. *Dropped:* no hold on a
lathe, because a stock that moved away from the chuck looks the same in the document.

**Effect on old projects:** a file opens unchanged. A job whose vise stands off its own stock now holds the post,
until the vise is seated or the user says that the part hangs.
