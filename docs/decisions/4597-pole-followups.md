## #4597 - Beside the pole: the tilt is solved for the held turn; a move with no tip time is timed by the rotary ceiling

Two follow-ups to the rotary-chain solver's pole cases (section 3 of the #4597 record, now in `RECOMMENDED.md`).
Nothing calls the solver yet, so neither changes posted output.

**The tilt is solved for the turn that is held.** Through the pole (`ρ ≤ pole tolerance`) the turn rotary is held: it
keeps the modal angle, or, with no modal pose or a modal turn outside travel, the nearest angle in its travel. The
held turn is now moved into travel first, and the first angle (the tilt) is solved for that held turn, so the tool
axis error stays at most `ρ`. Why: `solve_pose` solved the tilt for the modal angle and only then moved the turn into
travel, so the posed tool axis could be off by up to about twice the pole tolerance. Test:
`beside_the_pole_the_tilt_is_solved_for_the_held_turn_inside_travel` (C travel (170, 190), no modal pose, an axis
0.9e-3 rad off the pole: 1.79e-3 rad off before, within 0.9e-3 after).

**Near the pole, a move with no tip time is timed by the rotary ceiling.** The near-pole rate check uses the tip
time of the block (`tip length / F`). A move with no tip length (a pure reorientation) and a rapid have no tip time.
Their block time is the rotary bound of 3.10, so the post slows them to the ceiling, and they are not refused for
rate. With no ceiling stated, they are refused, as each move beside the pole is. This was already the rule; the code
comment and this record now say so. Test: `a_move_with_no_tip_time_beside_the_pole_is_timed_by_the_rotary_ceiling`.

Cost to change later: both live in `crates/post/src/kinematics/chain_solve.rs` and `segment.rs`, and each has one
pinning test.
