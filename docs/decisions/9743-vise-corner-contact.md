## #9743 - Jaws that touch the stock on two edges only hold the post

**Decided:** The seat check reads where along the jaws the stock touches each jaw, within its own contact of 0.02 mm. To turn the stock, the far end of one contact is pressed against the near end of the other. The distance between these ends is the lever. The stock is held when a turn each way has a lever of 0.2 mm or more. If not, the vise is a hold ("the jaws touch the stock on two edges only ..."), and `seat_fixture` refuses by name. The word that a part hangs, or that a person looked at the machine, does not cover it. The rule is the same for the plain jaws, plain soft jaws (one or two), a vise on parallels, a stock that a setup takes over, and a vise beside the stock that the seat would bring to it.

**Why:** The check compared only the width between the outermost points with the opening. Two corners of a turned block have that width too. The hold after a turn was only "a jaw stands in the stock", so the seat closed the jaws on the corners and the hold was gone.

- The contact decides, not an angle. A true round touches on two lines that are opposite each other, and has a lever of 0.4 mm at 2 mm diameter. A flat face over a point is held too, because a turn opens the jaws.
- **A turn of 0.12 degrees or less does not count.** Closing jaws turn a stock that they touch on two edges until a side of it lies flat, and then it stands. The high points of a casting (points 25 mm apart, up to 1 mm deep) need 0.03 to 0.11 degrees for that, and `main` posts such a part. The issue wants 0.5 degrees held. A block of 100 mm is held at 0.13 degrees and accepted at 0.11. A small part can be accepted a little over 0.12 degrees too, while it is out of square by less than 0.04 mm, two times the contact.
- Two opposite corners never settle by a small turn: the width between the jaws is at its largest there.
- **Only what is proved is a hold.** A false hold stops a good job, so each doubt keeps the answer of the other rules:
  - The contact of a small milled round is shorter than a grid cell. A cut stock with exact sides is read between the columns, not on them.
  - A stock that is known to a grid cell only has the widest contact that it can have.
  - A round from a mesh has flats, and its two contacts can miss each other. It is a round when the contacts are not more than 0.27 of the width apart, and the outline turns by 33 degrees or less at each contact. With 11 flats or more it is a round at each angle.
  - **A stock that ends in the jaws is no edge (#8587).** A flat side with only its last 0.05 mm between the jaws has no lever there either, but its fault is the small grip, and that is a warning. So a contact at the end of a jaw is read 1 mm past that end, when the stock is no higher there. A corner at the end of the jaws stays an edge. The shape of a round whose middle is near the end of the jaws is read past that end too.
  - The high points of a casting are two edges too, but the jaws find other points after a very small turn. A side that is less even than it is out of square is not judged.
  - That holds only for a side that leans to the jaw by 3 degrees or less. A side with a relief in its middle looks uneven at each angle, and it stands on its lands at the ends. Measured on 8,000 blocks of 100 x 60 mm with rough sides (points 5 to 50 mm apart, up to 3 mm deep, equal over the height or not): the largest lean that such a side needs is 1.56 degrees.

**The stock of the shape Box in the issue:** `turn_part` does not turn such a stock. It stays square to the setup and becomes larger round the turned part (#561): 100 x 60 mm becomes 115.972 x 108.100 mm at 37 degrees. The jaws then have flat faces of the stock of the document, and the program faces the larger block. This job stays accepted. The fault of the issue is there with a stock from a model, which turns with its part, with the same openings (108.100, 68.487 and 60.870 mm).

**Considered and dropped:**

- A limit on the angle of the turn: a round can have each angle, and a hexagon bar has a flat at each 60 degrees.
- A refusal in `seat_fixture` only: the same state comes from a vise that is moved by hand, and from a saved project.
- A limit on how far the jaws close, about 0.1 mm: it also accepts small bars that turn by some degrees.
- A least width of the contact: 0.5 degrees on a block gives 2.3 mm, more than a round of 60 mm has.
- The contact on the columns of the grid: it held milled rounds of 3 to 8 mm.
- A hold on a Box stock whose part is turned by an odd angle: its faces are flat in the document, so the contact rule has nothing to say there.

**Two questions, one answer:** `vise_grip::on_faces` (#788) asks if a page can say that a grip is right, and if a turn in the vise can go. It is stricter: in a doubt there is no good word. This rule asks if the post must be held: in a doubt there is no hold. A page shows the finding of the check first, so it never calls a grip right that the post holds. `seat_fixture` and a raise do not close or keep the jaws on two edges, and a turn in the vise says it with its own words.

**With the block rules of #9721 and #10009:** both are asked, and neither hides the other. A block that the seat has named in its hold is named one time. A vise with no stock in it has no grip to judge, and a block in its jaw is held by the rule of #10009. The hold names a block in a jaw or in the bed, and the two edges. A block in a jaw goes out first: "stand the block between the jaws" is the advice, and no step is offered. A block that carries the part sets the height at which the jaws are read. The steps of the seat and the walls of a nest are in files of their own now (`seat_check_steps.rs`, `seat_check_nest.rs`), with no change of the code, because of the limit of 400 lines.

**Not covered:** the nest of a soft jaw, a stock that is tipped about the length of the jaws, a pair of mod vise blocks on a plate, a chuck, an ellipse on its long axis, rounded corners that are up to 0.27 of the width apart along the jaws (from a radius of about 0.25 mm; at a radius of 1 mm also up to 15 degrees off the opposite point), a D-shape on a blunt corner, opposite flats of 0.2 mm or more, and a side with a relief in its middle whose lands are shorter than one eighth of it, when it is 3 degrees or less off its flat face and the relief is deep enough (0.3 mm at 0.5 degrees, 3 mm at 3 degrees on 100 mm). Such a part posts, as on `main`.

**Held, and it can be a right job:** a rough side with few high points. With points 50 mm apart and 1 mm deep the side is one or two long flat pieces, some tenths of a degree off the jaw, as a block at 0.5 degrees is. Held in runs of 200 blocks: 46 with points 50 mm apart, 6 with 25 mm, 0 with 12.5 mm or less. The words give the turn to the nearest flat face, with its way: "0.35 degrees counterclockwise, seen from above".

**Cost to change later:** The rule is one file, `seat_check_contact.rs`, with eight numbers. The reading is `held_stock_outline.rs`. No stored field and no project format changes.
