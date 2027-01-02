## #8946 - A 2D program that is held for a link through stock posts with its links over the clearance plane

**What was decided.**
- The motion planner does not change. The plan of a 2D Pocket, 2D Offset, 2D Adaptive, Circular or 2D Contour is made and judged as before. A plan that posts goes out as it is.
- Where the rapid law finds a rapid in the stock (`RapidInStock`), each link of the finished path that crosses under the clearance plane goes straight up to that plane, across, and straight down by a rapid to its own end point (`operation/lifted_links.rs`). The cuts, their order, each entry and each end point stay.
- All the laws of a finished path then judge the lifted path. It goes out only where nothing in it holds the post, and where it has no finding that the plan does not have at the same move. In each other case the plan goes out as it is, with its own findings, and the post holds it as before.
- **Each crossing link is lifted, not only the links that the law names.** The rapid law reads the disc of the tool at points (`crates/sim/src/verify/rapids.rs` states the bound). It can read past a sliver of stock. With only the named links lifted, 8 of about 50 programs that our own reader read posted with an unnamed link through such a sliver (0.1 to 14.5 mm high, 0.015 to 0.3 mm2). A program that was held did not cut air there before, so it must not post with that link. No link is lifted where the clearance plane is under the top of the stock block, so a lifted link crosses over all of the stock. A lifted path has no sideways rapid under that plane. So the cusps of a bull-nose, which the rapid law does not see (#9658, it takes each cut as the cut of a flat end), cannot stand in a link of it.
- **Each way down is read over the whole disc of the tool** (`operation/way_down.rs`). The lifted path goes out only where the column under the tool is open at each place where a rapid comes down under the top of the stock: each square of the disc, down to a half side of 0.002 mm, was taken whole by one cut before it (read with the corner radius of the tool), or by a cell of the stock ahead that is surely cut. A hair of stock at the rim closes the way too, where the stock is a box. The stock of a model is read at the centres of the cells, so this reading does not see a rib between two centres; there the rapid law holds the job, because it reads the faces of the model. Without this reading, 10 of 339 programs came down through stock that the rapid law does not name: 3 through a sliver (1.5 to 9.8 mm high, 0.009 to 0.026 mm2) and 7 through a hair at the rim. The plan has the same end points, but the post holds the plan.
- An operation that a pattern folder copies keeps its plan: the laws read a path at its own place, not at the copies. A folder that cuts at the place of the operation only copies nothing. An operation that a folder copies after it was lifted is Stale (`at_a_copy` reads the note of the lifted path), so it cannot post before it is made again as the plan.
- **Saved paths.** The lift has no stamp salt. A saved program that posts stays as it is and is not Stale. A saved program that is held cannot post; Generate on the operation, or on the whole program, makes it again and lifts it. "Regenerate stale" does not, because the operation is not Stale. This is the rule of #8889 in the other direction: a salt would make programs Stale that do not change.

**Why.**
- Seven earlier versions of this change planned the operation again with other link planes and compared the two plans. Another plane gives another entry, and another entry gives other cuts. Each version let a program post that cut something the plan of before did not cut; the last one cut up to 13.7 mm deep on a pattern copy in a program that was held. A path with the same cuts needs no such comparison.

**What was considered and dropped.**
- To cross a little over the stock and not at the clearance plane: dropped. It needs a reading of the highest stock under each link. The clearance plane is a height that the program already uses, so the machine travel does not change.
- To feed down to the end point where stock stands in that column: dropped. It is a feed that the plan does not have. These programs stay held.
- To read each sliver exactly in the rapid law itself: not done here. It would change the verdict on programs that post now.

**The second point of the issue: a 2D rapid down keeps its plunge height over carried stock.**

The rule, decided on the issue: a rapid down ends the plunge height over the stock that stands there, also where that stock stands over the retract plane. The clearance plane caps it: a clearance plane inside the plunge height is where the rapid ends.

- `descent_dive::feed_down_over` and `contour_ring_link::ring_dive` give `FeedStart::rapid_stop` the plane of `start_plane::carried_hop` of the material, not the retract plane.
- With Blend turns (#9219, `9219-blend-level-drop.md`), the material under a dive is `blend_rest::rapid_top`, which can stand over the top of the level: the raised plane and the stop both read it. The name of a deep feed through that rest is still decided against the retract plane, as #9219 made it, so no hold or note is lost.
- `tab_lift::TabLift` (#8648) came down by rapid to the top of the stock itself. Where the stock reaches the rapid that it replaces, at the same height too, the feed now starts the plunge height over it. The rule that #8648 stated for this, "not at the plunge height over it", is replaced. A stated feed start still raises the traverse of a lift and not the start of its feed, as before: with no plunge height the rapid down ends on that stock.
- `ring_dive` and `contour_step::engage_level` cross at the plane over `contour_arc_lane::rapid_top`, the top that the dive after the crossing reads. In a tilted (3+2) frame that is the top of the stock: before, the rapid across went at the retract plane, through the stock, as on `main`. In an upright frame it is the same top as before, and no path changes by this. In the application this changes a verdict: tilted 2D Contour jobs with a retract link and stock over the retract plane were held (`RapidInStock`), and the ones that were measured now post, with no rapid and no plunge in the stock.
- Each saved path that can change is Stale once (`operation/stamp_8946.rs`, the #3704 law): 2D Contour, Pocket, Offset, Adaptive and Circular; a rings Bore, for the stock over the mouth of a hole; a Trace and an Engrave, for a sketch mark, which reads the top of the job's stock. The stamp does not know where the stock stands, so a program that does not change is Stale too. The saved stamps of the shipped examples are renewed; their saved moves are the same.

**Where the rule does not reach.** With the material at the retract plane, or under it, the retract plane still caps the stop (`FeedStart::Auto`): at the same height a plunge outside the tab lift ends its rapid on the material. A rapid down can be new: where the feed start was at or under the end of the cut's lead, `main` fed the whole way down, and now a rapid ends the plunge height over the material (a 2D Contour with a vertical lead-in of 10 over Top Z 0, material to Z 10 and a plunge height of 2: `main` fed from Z 25, now a rapid goes to Z 12). The first descent of a bore (`contour_bore::bore_entry`) still reads `entry_top`: in a tilted frame its rapid down can end under the top of the stock, as on `main`. That was measured in the motion planner only.

**Why.** A rapid that ends on the nominal top of the stock has no margin: a blank that is 0.2 mm higher is hit at rapid speed. The time that it costs is a few millimetres of feed.

**What the comparison with `main` showed** (`main` 120290aa79).
- 4188 motion cases (2D Contour, Pocket family, Circular): 791 paths change, all with carried stock over the retract plane, and the only change is a higher stop of a rapid (0.5 or 2 mm, the plunge height).
- 240 cases in the application: 60 paths change in the same way. No verdict changes: 216 post and 24 are held, as on `main`.
- Sketch Trace, sketch Engrave and rings Bore over stock of Z 8.5 and 10 with the retract plane at Z 8: the first rapid ends 2 mm higher, and they post as before.

**Not changed, and the same on `main`.** A Circular ramp starts 0.1 mm over the top of the stock, whatever the plunge height. That is the start gap of the ramp, not a stop over the material.

**Cost to change later.** Small: the call sites named above and one salt. A change of the rule makes the paths in scope Stale once more.

**What stays held (open under #8946).** The counts are the rapids that the rapid law names, in a rectangle of 17.29 x 9.16 mm with the stock top at 10, the retract plane at 8 and Top at 7; they are the same on `main` and with the rapid-down rule.

| Row | Measured | Why it stays held |
|---|---|---|
| A link that ends on standing stock, a sliver or a hair of it included (Zigzag: the pass along the wall starts 0.014 mm beside the end of a row) | held, 1 rapid named | To lift such a link needs a feed down that the plan does not have. |
| An operation that a pattern folder copies | held, 6 rapids named | The laws do not read the copies. |
| A mill-turn machine | held, 6 rapids named | The lift is not shown to be right there. |
| Clearance plane at 9.5, under the top of the stock block | held, 6 rapids named | A link at that plane does not cross over the stock. |
| A link inside a span with cutter compensation | no held case found | A move of it changes the path that the control offsets. |
| An operation in a tilted (3+2) setup | not measured | `generate.rs` lifts only in the untilted frame, and `way_down.rs` reads a column along world Z. |
| A first approach that goes down into the stock | not measured | The lift changes links only. |

**Cost to change later.**
- Small. Two modules and one call around the laws of an untilted path in `generate.rs`. Nothing else reads it but the stamp status.
- `operation/way_down.rs` stays in `app`, though it reads none of the five of "`app` holds the document" (`docs/process/code.md`): it imports `super::lifted_links::Lifts` and `super::fixture_route::rapid_runs`, which are items of `app`, as `air_stock.rs` and `prior_reread.rs` also stand there with work on values only. A move to `camcraft-sim`, which owns `Dexel`, takes `Lifts` and `rapid_runs` along; `lifted_links.rs` and `fixture_route.rs` then import them from there.
