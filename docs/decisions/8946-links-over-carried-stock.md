## #8946 - The links of the 2D Pocket family cross over carried stock

**What was decided.**
- The hop plane of a 2D ladder (`Motion::hop_z`) is raised over carried stock when the ladder is made (`Motion::over_carried`): stock top plus plunge height, never over the clearance plane, never under the retract plane. This is the rule that #8810 made for some traverses (`motion_hop`), now for each pass link and level link of 2D Pocket, 2D Offset, 2D Adaptive (Spiral), Rest and Circular. The hops of the Trochoidal method use the same rule.
- A dive's rapid stops at the plunge height over the carried stock. It was held under the retract plane, so it stopped on the stock itself. The same holds for the ring-to-ring dive of a 2D Contour.
- A Circular with a Ramp entry starts its ramp 0.1 mm over the stock (#1807). Its links clear the stock by the user's own plunge height.
- A link over carried stock never stands down more than the link of the retract plane did (a named stand-in, a dive into the stock, a refusal), at a pass start (`push_restart`) and at a level link (`main_level_link`). Where the entry from the retract plane stands down no more and starts over a column that the path already cut, it is that entry: the tool crosses over the stock and comes down that column (by a rapid under the full disc of earlier cuts, else at the plunge feed). Where the column is not cut, the entry is planned from the raised plane, through the stock. Where that one stands down more, the link is the one of before, move for move.
- The application asks for the carried top where an entry rapids down into the stock, as before (`carry_need`). Where no entry does, but a traverse crosses under the stock (a plunge height of zero, or one that already clears the stock), the path stays as it is: its entry and its cuts do not change, and only the traverses that cross under the stock rise over it (`carry_need_linked`, `raise_links`). What the operation itself has cut is not read there, so a link over its own cut can rise too.
- A scoped #3704 salt (`stamp_8946`) covers 2D Pocket, 2D Adaptive, 2D Offset, Circular, and a 2D Contour with an Auto feed start and a plunge height over zero - only where the highest material that the setup can have is over the operation's retract plane. All other operations keep their stamp.

**Why.**
- Stock that an earlier operation left can stand over the retract plane. A link at the retract plane then crosses that stock by a rapid.
- The plane is raised in one place, so a link, the drop after it and the fed retract all read the same height.
- With no stock over the retract plane, no path changes.

**What was considered and dropped.**
- To send each such link to the clearance plane: dropped, because it makes long air moves where the stock stands only a little over the retract plane.
- To plan each entry from the raised plane: dropped. An entry that fits from the retract plane may not fit from there, at that link or at a later one, and programs that post today were refused or got an axial dive. The entry from the retract plane is kept where its start column is cut.
- To keep the entry from the retract plane in every case: dropped. Where its start is over uncut stock, the tool must get down to it through that stock. Then the entry is planned from the raised plane; only where that one stands down more does the old link stay, and the post judges its rapid as before.
- To give the carried top to the generator where only a traverse crosses under the stock: dropped. It moved the first entry of a program that had no fault (an arc entry became an axial dive).
- To salt every operation of these kinds: dropped, because most have no stock over the retract plane and would be Stale for nothing.
- To read the carried top outside the operation's region too (a link over the gap of a U crosses stock that is not in the pocket): not done here. The post holds such a program, as before. The wider read would also change programs that post now.

**Cost to change later.**
- Small. The plane is in `start_plane.rs`; the callers are `axial_entry.rs`, `adaptive_troch.rs` and `contour_ring_link.rs`. A new kind that gets a carried top must also be added to `stamp_8946`.
