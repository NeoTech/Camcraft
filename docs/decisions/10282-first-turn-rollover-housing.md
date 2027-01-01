## #10282 - Check every wrap direction and the spindle housing on the first rotary turn against part and stock

**What was decided.**
- `FirstTurnLaw::new` and `FirstTurnLaw::stays_out` now accept the machine's stated spindle housing `(z0, r, len)` (sharing `Reach::with_housing` with `FirstTurnProof::new`), and `FirstTurnLaw::strikes` returns `FirstTurnHit { part, housing }` distinguishing tool strikes from spindle-housing strikes.
- `rotary_first_law::problems` and `Start::clear` evaluate `stays_out`, `FirstTurnProof`, and `FirstTurnLaw::strikes` across every way in `rotary_first_steel::rounds(machine, &turn)` (posted way first, then each wrapping table alternative), reporting a strike on the posted way when it hits, or naming `other_way` (and `rollover false`) when only another way round strikes.
- Removed the obsolete disclaimer from `why_work_unread` that claimed stating rapid rates still did not check the other way round; `why_work_unread` now names the unread alternative way when only that way is `Unread`.
- Updated `first_turn_rates` tool-only rapid-rate tests (`a_strike_is_held_with_each_rate_taken_out_of_the_machine_file`, `the_last_digit_of_the_first_pose_does_not_turn_the_verdict`) to clear `spindle.body_diameter`/`body_length` (the 90 mm `tilthead.mch` housing hits the 120 mm bar at `X=-63` even in proportion / with `Z` unstated), and updated `a_turn_with_the_spindle_housing_in_the_bar_is_not_proven_clear` to expect the caught housing strike.

**Why.**
- Previously `FirstTurnProof` received `housing` and checked `rounds`, while `FirstTurnLaw::stays_out`, `FirstTurnLaw::new`, and `Start::clear` checked only the cutter stack and only the posted turn. Whenever `FirstTurnProof` did not prove clear (e.g. with rapid rates stated, or on long bars / wrapping tables), a housing strike or an other-way strike against the part or stock passed silently.

**Considered and dropped.**
- Appending the housing band directly onto `Cutter` in `crates/app`: dropped because `Cutter` represents the tool assembly itself (and `FirstTurnLaw` needs to know whether the housing or the tool struck so the finding names `"the spindle housing"`).

**Cost to change later.**
- Low: `FirstTurnHit` and the `housing` argument on `FirstTurnLaw::{new, stays_out}` are isolated to `verify::rotary_first` and its single production caller `operation::rotary_first_law`.
