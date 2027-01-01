## #8273 - A 2D Contour with the Arc entry starts on a straight side

**Decided:** Part 3 of #8273. Where the first descent of a 2D Contour or the one between two levels is an Arc, the automatic start of a ring is the middle of its longest straight side along X or Y (`machining2d/contour_start_arc.rs`, called by `contour_start::seat`). The arc is tangent to the first cut, so there it posts as one G18 or G19 arc. On a corner arc of the ring it has no standard plane and posts as many short chords. A way down that is not taken as an arc, for example into stock at the first level, stays the named plunge that it was.

- The side must have room for the whole lead at each end, and for the arc over the lead-in. Of the 24 longest such sides, the longest that has it is taken. If none has it, the start stays where it was.
- A start where the arc is along an axis already, and has room, stays. So does a picked start, and a ring with compensation in the control or with wear compensation, which has a start law of its own.
- A job with tabs keeps its start on each level. The levels with tabs start where the tabs are measured from, and a level over them at another place would leave their first way down in uncut stock.
- The arc is read as the generator plans it: from the end of the lead-in in the size that has room, with its extension, and as long as the largest drop makes it. Outside that drop is one stepdown. In a bore the first level goes down from the plunge height over the stock, and each lower level keeps the radius of its arc.
- A start where the tool goes down over air stays, if it would go down over stock at the side. That is read where the tool drops to the arc. For an entry other than Arc it is read at the lead-in too.
- A tool that does not cut at its centre goes to a side only where its way down there is over air, and in a bore its start stays. Over stock, or where an arc finds no room in a bore, its job is refused at one start and not at another one. So it keeps each job that it had.
- Outside with no lead-in the arc is not taken, so the start stays. Inside with no lead-in it is taken, along the first cut. In climb milling the old start of a bore goes along a side already, but the arc to it comes out of the corner, where it has no room. Each level was a named plunge into stock, and is one arc now.
- With the level link Keep down the start stays. There the tool goes down on the ring itself, and the middle of a side has no room for an arc: it became a plunge.
- "Axis-aligned start" stays an option. It is for each entry, and it has a tolerance of its own. This rule comes after it, and keeps its start where the arc has room there.

**Why:** A user with a Centroid control reports that the machine does not run smoothly at the arc approach of a profile. In the job of the issue the start was on a corner arc, 0.067 mm before its end. Each level went down on 13 short G1 moves, and a move of 0.067 mm came after each lead.

**What changes in a program:**

- The plate of the issue in our tests (100 x 60, corners R8, D6, stepdown 2, lead arc R3 or linear 5): one arc on each level in place of 9 chords. The ring itself is the same. It begins at another place.
- `kernel_contour_outside_arc_lead.cl` is recorded again: 31 moves in place of 45. It is the one pin of the old planner that moves, and the one that has an Arc entry on an outside contour. Its ring and its named dives stay.
- Some outside jobs with a tool that does not cut at its centre were refused, and post now. The check did not change: it refuses a straight way down into stock. The drop to the arc was over stock, and is over air now, past the edge of the stock.
- We compared 21,120 jobs with `main`: 11 outlines, 5 stocks, both sides, 4 leads, 3 pairs of a tool and a stepdown, with a tool that cuts at its centre and one that does not. All 15,580 jobs that `main` posts still post, and 316 more, all outside at the edge of the stock. Of the 15,580 jobs, 2,450 go down on chords in place of 7,418.

**Considered and dropped:**

- To turn "Axis-aligned start" on by default. It moves the start of each other entry too, and it does not ask for room.
- To let a tool that does not cut at its centre go to a side over stock too, and to a side of a bore. More jobs post then, but some jobs that `main` posts are refused.
- To post an oblique arc as a real one. No control has a plane for it (#18).
- To move the start of a ring with no side along an axis to its longest side. The arc stays oblique there, so only one short move would go.

**Limits:**

- A part that is turned in the setup, or a round one, has no side along an axis. It keeps the chords, and the note says so.
- Parts 1 and 2 of #8273 stay open.
- A saved path does not read as out of date. It is still right, and it gets the new start when it is generated again.
- Where two parts stand near each other, the cut of the other part can have opened the old place of the drop. At the side the tool then goes straight down into stock on more levels, by one stepdown at most. Only a tool that cuts at its centre does that, and each such dive is named. In a bore the step down to the arc of a lower level can take a part of a stepdown there, as from other starts.
- The start is searched on each level. For an outline of 10,000 points the whole plan takes 0.5 s to 2.2 s, against 0.2 s to 1.1 s with a plunge entry.
- V2 does not plan the Arc entry yet (#8324), so it does not have this rule.

**Cost to change later:** the rule is in `contour_start_arc.rs`, with one call in `contour_start::seat`. `lead_fit.rs` shares one function with it. No stored field and no file format changes.
