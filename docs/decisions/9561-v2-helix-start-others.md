## #9561 - the helix of V2 2D Adaptive and V2 Trochoidal Slot starts at or under the clearance plane

**What was decided.** The two planners ask `v2_helix_start.rs`
`under_clearance` for the helix of each level, as V2 2D Pocket does
(`8896-v2-helix-clearance.md`). Where the helix at the ramp angle would start
above the clearance plane, the level keeps the count of half turns and gets a
flatter helix that starts at the height that is asked: the stock top plus
0.5 mm, or the clearance plane where that is lower. A path with a flatter
helix has one note, with the ramp angle and the flattest angle of its levels.

**Why.** It is one defect of one shared stage, so it gets one rule. The start
goes down to the height that is asked and not lower, so it is never in the
stock. The count of half turns stays, so a flatter helix is never steeper than
the ramp angle, and its turns stay at the same places in X and Y. A helix that
starts at or under the plane keeps its path to the bit.

**The Trochoidal Slot has no ramp angle setting.** Its helix uses the ramp
angle of a planar link (3 degrees). The note gives that number.

**The stamp.** #8896 did not change the stamp, because a V2 path cannot be
posted. Here a V2 path of the two kinds that was made before reads Stale one
time (`stamp_9561.rs`), as for #8831: the moves change on unchanged inputs,
and a simulation of the old path shows the high start. No setting alone tells
which paths change (the heights are resolved, and the levels, the tool and the
stock top count too), so the salt covers the two kinds under V2. No v1 stamp
and no stamp of another kind changes.

**Not in this change.** The entry ramp of the old 2D Adaptive is a different
planner. V2 2D Pocket and V2 2D Offset keep their stamps.

**What it would cost to change later.** One call in each planner and one salt.
