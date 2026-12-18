## #4800 - Waterline band load limit is advisory

**What was decided.** Keep Waterline at fixed stepover. Treat the stepover-derived engagement limit as advisory. Preserve option A's ring order, which keeps the old planner's start-side order.

**Why.** The Waterline recipe spaces rings at the stepover and passes `LoadControl::None` to the load stage. The load stage reports guide reads above `stepover / D` (`3752-kernel-pocket-recipe.md`). This is the guide load reference. The band uses `RingRef::Part` under #4652. The generic Waterline ring reference depends on the region. The load-control record describes constant engagement as pass insertion and notes that it can cost more passes than an optimal ladder (`4026-kernel-load-control.md`). The order decision preserves the old planner's Inside and Outside meaning (`4652-start-side-order.md`). K6 final-feed attribution is law-suite diagnostic information. Its meter uses a separate 60 degree reference for the 2 mm stepover and 4 mm tool radius, from `acos(1 - stepover / radius)`. The meter allows one 2.5 degree rim sample above that reference (`crates/motion/tests/kernel_laws/fixture.rs`, `crates/motion/tests/common/law_measure/engage.rs`). Crossing and reach checks still apply.

**Considered and dropped.** Dropped pass insertion to enforce the advisory limit. It changes the fixed-step Waterline recipe. Also dropped recovering a smaller raw move count through arc representation. Arc representation can change counts.

**Cost to change later.** Enforcing the guide limit requires a Waterline pass-spacing or insertion policy and pinned path readings. Changing ring order requires revisiting the start-side rule and its laws.
