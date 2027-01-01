## #8273 - A 2D Contour with the Arc entry starts on a straight side, where that path is better

**Decided:** Part 3 of #8273. A 2D Contour whose first descent or whose transition is an Arc is made with its usual start. Where that path has the note of the short chords, the application makes a second path, with each ring started in the middle of a straight side along X or Y. There the arc is tangent to the side and posts as one G18 or G19 arc. The application measures both finished paths, and posts the second one only where it is better (`app::operation::generate::side_start`).

The second path is posted only if all of this is true:

- It has fewer chords.
- Its straight ways down into stock are in no reading worse: the deepest one, the sum of their depths, the same sum with the mean depth over the disc of the tool, and how far stock reaches in under the tool from its rim (`camcraft_motion::ways_down`).
- Its arcs and ramps down have no more stock under the tool, where a steep move counts more than a flat one. This reading can be 5 % more, because the stock beside a corner and beside a side is not the same.
- It has no more warnings of any kind, and nothing holds it where the usual path posts.

A refusal of the usual path is the answer, as before. A refusal of the second path changes nothing.

**The stock that the paths are read in:** the stock of the setup, less what the program ahead cut. The second path is read in the most stock that can stand there, and the usual path in the least that surely stands there. Where the program ahead cannot be read, or no stock is stated, the least is no stock. Then the second path is posted only if it does not go down into stock at all.

**The start:**

- The side must have room for the whole lead at each end, and for the arc over the lead-in. The sides are tried from the longest one, and two of them are made into paths (`Approach::arc_side`, `machining2d::contour_start_arc`).
- A ring that goes down on one arc already keeps its start. So does a picked start.
- `arc_side` is 0 for each saved file and for each direct caller of the kernel. Only the application sets it, for the second path. It is not saved.

**Why:** A user with a Centroid control reports that the machine does not run smoothly at the arc approach of a profile. In the job of the issue the start was on a corner arc, 0.067 mm before its end. Each level went down on 13 short G1 moves, and a move of 0.067 mm came after each lead.

**What changes in a program:** a job that had the chords can start at another place of the same ring, and goes down on one arc for each level. A job without the chords keeps its program.

**Readings:** we compared 20,000 random jobs in the application with their usual path, which is the one of `main`. They have 10 outlines, one part or two, 3 tools, 8 leads, 5 pairs of entry and transition, all level links but Keep down, and an operation ahead in each fourth job.

- 16,645 jobs generate, before and after. None is lost, and none is held that was not.
- 10,439 of them go down on chords before, and 2,503 after.
- No job has a straight way down into stock where its usual path has none. Read on a height grid of its own with cells of 0.1 mm, the deepest way down is at most 0.14 mm deeper than before.
- 108 jobs that were held because feed moves cross post now. The check did not change. The chords of two levels crossed each other, and the arcs do not.
- In 6,000 jobs with Keep down, 3,326 go down on chords before and 1,431 after. 3,000 jobs with tabs keep their path.

**Considered and dropped:**

- A rule in the kernel that reads the way down before the path is made, and then chooses the start. Two heads of this change had it. Each missed jobs: a tool that cuts at its centre has no stock in the kernel, a transition that is not an Arc goes down on the lead-in, and a small arc sweep makes the arc shorter. A review found plunges of up to 10 mm that `main` does not have. The finished path has all of this in it.
- To give the kernel the stock for a tool that cuts at its centre. Other rules read that field and would change too.
- To post the second path only if it has no straight way down into stock at all. In the middle of a block the arc of each lower level starts over stock that the level above did not cut, on a corner as on a side. So the job of the issue would keep its chords.
- To turn "Axis-aligned start" on by default. It moves the start of each other entry too, and it does not ask for room.
- To try more sides. Of 100 jobs that have the chords, one side helps 60, two help 76, three help 80 and four help 83. Each side more is one path more to make where no side is better.
- To post an oblique arc as a real one. No control has a plane for it (#18).

**Limits:**

- A part that is turned in the setup, or a round one, has no side along an axis. It keeps the chords, and the note says so.
- All rings of an operation go to a side together. If one of them goes down worse there, all keep the usual start.
- These keep the usual start: a job with tabs, because the tabs are measured from the start. A member of a pattern folder, because each copy can stand over other stock. An operation on a tilted plane, because its stock is not read. A tool that is not a flat end mill, because the ways down are read as the cut of a flat end.
- The level moves are not compared. At the side a lead can cut stock that the usual lead did not meet. The ring cuts the same stock beside it.
- A job that has the chords is planned up to three times. In a test build an outline of 1,000 points took 0.9 s in place of 0.4 s, one of 10,000 points 51 s in place of 23 s, and a plate with 117,000 facets 1.0 s in place of 0.7 s.
- Parts 1 and 2 of #8273 stay open.
- A saved path does not read as out of date. It is still right, and it gets the new start when it is generated again.
- V2 does not plan the Arc entry yet (#8324), so it does not have this rule.

**Cost to change later:** the choice is in one file of the application, with one call in `operation::member::run_job`. The reading is one module with no other user. No stored field and no file format changes.
