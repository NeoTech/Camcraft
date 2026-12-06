## #4664 (#3265, #3286) - The wire ISO post reads a wire number as a number only

**What was decided:**

- `has()` in `assets/posts/wire-iso.cps` accepts only a finite JavaScript
  number (`typeof v === "number" && isFinite(v)`). The global `isFinite`
  converted its argument first: a hand-written `PARAM WireU ""` posted
  `U0.`, `true` posted `U1.` and `0x1A` posted `U26.`. Now each is refused
  by name ("PARAM WireU is not a finite number"), and its section writes
  no cut. An empty text is named as "an empty text" in the message.
- The change is in `has()` itself, not in a second helper for the wire
  parameters only. The positions and arc centres that `has()` also reads
  come from the stream parser as numbers, so a strict check changes no
  program: the 512 script goldens are byte-identical.
- A refused `WireTaper` on an angle-word machine gives one message. The
  second message ("an angle-word taper needs one stated angle") is skipped
  when the taper refusal already names the cause.
- #3286: the refusal of a non-finite `OriginX` or `OriginY` already exists
  before the script. `wcs_rotate::apply` reads each origin with
  `read_finite` for every post, and the post stops with "stream parameter
  OriginX must be a finite number". The new test pins it for the wire ISO
  post. The script keeps its `has()` guard on the origin as it is; it
  cannot be reached through the engine.

**Dropped:**

- A strict check for the wire parameters only. It would keep the coercion
  for the other reads and give the script two meanings of "a number".
- A second, script-side origin refusal. The engine refuses first, so the
  script branch would be dead code without a test that can reach it.

**Follow-up:** `sodick-ln2w.cps` and `g-edm.cps` have the same `has()`.
A `source:agent` issue tracks them.
