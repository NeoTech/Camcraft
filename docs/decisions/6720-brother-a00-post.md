## #6720 - Brother CNC-A00 post (`brother-a00.cps`), the macro-less older control

**What was decided:**

1. Added one clean-room post, `assets/posts/brother-a00.cps` (`Brother A00 (CNC-A00)`),
   for the control of that name: the older, macro-less control of the
   `TC-31A/31AN/22A/S2A/32A/R2A/20A/S2B` family (manual `eTCOMNCPR5-1`, 2004-5-18).
   It is named for the **control**, not for one machine series: the manual is the
   family's, the differences that change a post are the control's, and the one
   machine it has been run on (a TC-S2A, 2001) is a sample of the family, not its scope.
2. Wrote it as a **refusing** post, not a converting one, wherever the A00 has no word
   for the intent. Each of these is refused by name, with a message, rather than
   posted as something the machine does not have:
   - a document whose unit disagrees with `machineUnits` (there is no `G20`/`G21`);
   - an XZ/YZ arc (there is no `G17`/`G18`/`G19`);
   - any move that commands `A`/`B`/`C` (no 4th axis fitted, none planned);
   - a floating tap holder, a tap above the machine table's maximum tap rotation, and
     a synchro tap on a machine whose definition says the spindle cannot rigid-tap;
   - a full circle with `useRadiusArcs` on (an `R` word cannot state 360 degrees).
3. `G100` is the tool change, and it carries the section's opening `X`/`Y` so the table
   moves during the change, at maximum Z. A section whose first record states no `X`/`Y`
   (a cycle, a probe) hands over nothing: `G100` is not given the *previous* section's
   last position, which the toolpath never names.
4. The return level is stated on **every** canned-cycle block, and one group carries
   several holes only where its return level is the height the toolpath traverses at.
   The modal repeat (`X… Y…` inside a group) therefore never crosses between holes at
   the `R` plane (#994/#1028).
5. `G77` synchro tapping only, with the lead in `I` and the `M241`-`M250` tap-time-constant
   decile both derived from the RPM (manual 12.3.12). The decile table in use is the
   `tapSpeedMax` option (600 rpm per step over 0-6000 by default, 800 rpm per step for the
   other printed table); rounding up through the finer table can only lengthen the
   constant, never shorten it. Open question 4 of the issue is answered this way: a
   `declaredOptions` entry, not a new per-post mechanism.
6. Probing is the control's own `G131` (touch) and `G132` (protected move), with
   `M320`/`M321` contact assertions behind the `probeAssertions` option and the result
   committed with `G10 L2 Pn`. `G31` is not written: it is listed but unspecified on this
   control and nothing on the machine has ever run it. The out-of-tolerance branch is the
   documented `IF[…] GOTO` form, behind `probeToleranceCheck`, off-switchable for a
   drip-fed program where tape run executes no macro branch.
7. Program text is uppercase and colon-free (the control stores no lowercase character and
   stores a colon as a capital `O`), there is no bare `G49` (manual 4.2 Note 3), and the
   footer is one block: `M9`, `G53 G100 X-240.`, `M30`. The park position is **machine**
   coordinates and the block says `G53` (#495), so it cannot be read in whatever work
   offset happens to be modal. The `safeRetract` option that offered `G91 G28` and was
   never read is removed rather than left declared and inert.
8. Registered the post in `BUILTINS` and in `embedded()` (`crates/app/src/posting_files.rs`),
   added it to `CYCLE_POSTS` in `script_cycles` (the hop-law checker read nine cycle posts
   and not this one, which is how a group that traversed at `R` could have shipped), and
   gave it a suite of its own plus a hand-authored `drill_pattern` stream with the same
   round-trip guard `full_circle_raw` has.

**Why:**

- The Prime Directive: a value this post cannot state correctly is refused loudly. A unit
  word, a plane word or a `G84` written for this control would either alarm or, worse,
  be read as a different command.
- The two blocks that move the tool unattended - the retract and the tool change - are the
  two the owner can least afford to be wrong, so both are stated in machine coordinates
  (`G53`) or in the coordinates of the section that owns them, never in an inherited one.
- The hop law (#994/#1028) is a property of the *program*, not of one post, so the gate
  that proves it has to read every post that can emit a cycle group.

**What was considered and dropped:**

- Naming the script for the machine series (`brother-tc-s2a.cps`). Dropped: one file would
  then exist per machine for a dialect that is one control's, and the next family machine
  would need a copy.
- Converting a mismatched document instead of refusing it. Dropped: the control's unit is
  a parameter, so a silent conversion would post a program whose numbers do not mean what
  the machine reads.
- Writing `G102`/`G103`/`G202`/`G203` for XZ/YZ arcs. Deferred, not dropped: their word set
  is not pinned by a golden here, and an unverified arc form is worse than a refusal.
- A `safeRetract` enum offering `G91 G28` / `G53`. Dropped: the footer is one `G53 G100`
  block by the owner's rule, so the option was never read.
- `#3006` as the "show the result without committing it" channel. Left out of the trusted
  path: manual 7-7 documents it as a message-and-stop, the machine reports it as an invalid
  message in MDI, and it is unverified from a stored program (open question 2). `#3000` is
  the channel the machine check confirmed.
- The air-cut kit (`docs/tester-kits/brother-a00/`) and the machine runs it exists for:
  deferred to the follow-up, see below, because the four unrun items (`G77`, the modal
  repeat, `G98`'s initial point, `#3006`) need the panel.

**Cost to change later:**

- Low for the dialect: the script is self-contained under `assets/posts/`, is exempt from
  the 400-line law as a post script, and is pinned by `script_brother_a00`, `script_cycles`,
  `script_dialects`, `conformance` and `drill_pattern_group`. A moved decision above is one
  edit plus its goldens.
- Not low for the machine: `G77`, the modal repeat, `G98`'s initial point and `#3006` are
  read out of the manual and have not been run. Until they are, the post is `drafted` in
  `site/content/guide/check-and-post/posting.md` and must not be presented as supported on
  the family.
