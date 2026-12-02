## #4417 - G43.4 posts write the joint angles of the machine's tilt chain

**Decided.** The nest of `tilthead.mch` means "A carries B", as
`assets/machines/AGENTS.md` says ("the nest chain is the kinematics"). The
Fanuc and Doosan DNM posts no longer write the stream's pose letters as
they come. They write the angles that the machine's A and B rotaries hold
for the stream's tool axis, for the nest order of the machine file.

The rule is implemented one time, in Rust (`machine::tilt_chain`,
`machine::tilt_solve`, `Chain::solve`). The post prelude's
`chainAngles(p, cutting)` calls it through the host call `__tiltJoints`
(`post::tilt_chain`), with the script's own `machine.rotaries` and its held
angles. The machine check (`machine::judge::pose_problems`) steps the same
rule over the moves of each toolpath (`JointTrack`), with the rotaries that
the script sees for that machine (`mirror`, then `script_props`). The post
engine sets the held angles to "nothing held" at each SECTION; the check
starts each toolpath with nothing held. So the check judges the joint
solution that the post writes. The design decision of the maintainer is
https://github.com/NeoTech/Camcraft/issues/4417#issuecomment-7288132132.

The rule:

- No A rotary about X with a B rotary about Y, or an upright pose: the
  letters are the joint angles.
- The outer factor of the tool-axis product is the parent rotary in a head
  chain, the rotary nearest the work in a table chain, and the table in a
  table-and-head machine. B outer: the letters. A outer: solved again.
- A outer: away from B = +-90 deg a pose has two solutions, 180 deg apart
  in A. Both are read from the serialized pose (whole millidegrees) and
  rounded to the word's 0.001 deg. Only a solution whose signed words fit
  both travels counts (the sign convention of #4436).
  - Nothing held (the first leaning move of a section): the principal
    solution (B in -90..90) first, then the second one.
  - Angles held: the solution nearest to them (the sum of the A and B
    turns). This is continuity: a path that passes through the pole
    changes branch with A held, and a path near the pole stays on its
    branch.
  - At B = +-90 deg any A gives the same tool axis: the post keeps the
    held A (A as solved when nothing is held).
  - No solution fits: the principal one, so that the travel refusal names
    its rotary and angle.
  - An upright pose (A0 B0) and a C-axis pose do not change the held
    angles.
- A cut (a feed, a plunge or an arc) whose chosen solution turns A or B
  more than 90 deg past the change of the tool axis has no continuous
  branch inside the travel: the nearer solution is at most 90 deg past
  that change while both are inside the travel. A large pose change in
  one cut turns the rotaries by about the axis change and is not a flip. The post stops and the check reports it, with the
  two poses and the turn. A rapid can position on either branch.
- Doosan compares the signed, formatted A word to the last one
  written. If the word moves A, the post releases a clamped brake
  before that block, including when only the incoming B letter changed.
  A machine that declares no release code gets the counted warning of
  main, once.

**Refused by name** (post and check):

- A and B both turn and the file does not state which rotary carries the
  other (a static mirror with no `parent` and no `turnsPart`).
- A rotary of the pair stated along -X or -Y turns: these posts write the
  angle unnegated.
- C turns as well on an A-outer chain: that pose is not solved.
- The post stops on an A or B word of the tilt pair outside its travel,
  and on a cut with no continuous joint branch. These errors prevent the
  standalone CLI from writing a partial NC file. The return to zero and
  the words of other rotaries (C, a lone 4th axis) keep the checks of
  main.

**Why.** The review of PR #4408 measured up to 27.3 deg between the
programmed tool axis and the axis that the machine reads, and a tool up to
0.37 mm into the model. A post must reproduce the CL axis or refuse.

**Dropped.**

- Refuse every pose that turns both A and B on an A-outer chain. Safe, but
  it refuses the shipped five-axis example on the shipped tilt head.
- Change the stream letters: the stream is machine-free and the sim and the
  dump read it. The joint angles belong to the machine.
- Change branches during a cut to keep both endpoints in travel. A feed
  rate cap slows the turn but does not correct the tool-axis sweep.
- Re-read the nest as "B carries A": the machine file and its AGENTS.md
  say the opposite.
- Choose each pose alone and refuse each branch change near the pole (the
  first form of this PR). It refused programs of the existing suites and
  let the check judge a different branch from the post.
- A JS copy of the rule beside the Rust one. Two copies drift; the host
  call keeps one.
- Throw when Doosan has no declared unclamp code. That is a separate
  change of brake policy, not part of this issue.

**Cost to change.** The rule is in `machine/tilt_solve.rs`; the chain
description and the check's track are in `machine/tilt_chain.rs`; the
host call is in `post/tilt_chain.rs`. A change of the rule changes the
post and the check together.
