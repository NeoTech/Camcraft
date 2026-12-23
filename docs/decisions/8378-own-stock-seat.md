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
3. **What cannot be judged is a warning at an own stock, not a hold**: a tilted fixture, or a stock that cannot be
   read. Nothing was measured there, and such jobs posted before.
4. **An imported or drawn fixture gets no new line** at an own stock. Nobody knows its seat, and each job with an
   imported vise would get a warning that does not depend on a change of the stock. **Limit:** such a fixture that
   did not follow its stock is not found.
5. **The warnings on fixtures under each other stay out** at an own stock. The gap between two fixtures is #8329.
6. **A bar that runs on through the bore of a chuck has no wrong seat.** Its end stands under the seat on purpose.
   The grip is judged as before. A gap over the seat holds the post.
7. **The way out is the same**: "Seat on the stock" (`SeatFixture`, MCP `seat_fixture`), one undo step, or the word
   that the part hangs in the jaws.

**Effect on old projects:** a file opens unchanged. A job whose vise stands off its own stock now holds the post,
until the vise is seated or the user says that the part hangs.
