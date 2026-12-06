## #5085 - The Sodick LN2W and G-EDM posts read a wire number as a number only

**What was decided:**

- `has()` in `assets/posts/sodick-ln2w.cps` and `assets/posts/g-edm.cps`
  accepts only a finite JavaScript number (`typeof v === "number" &&
  isFinite(v)`), the #3265 law that #4664 applied to `wire-iso.cps`. The
  global `isFinite` converted its argument first: a hand-written
  `PARAM WireTaper ""` read as 0 and posted a vertical cut, `true` read as
  1 and `0x1A` as 26.
- Sodick LN2W: the text goes through the existing non-finite refusal
  ("PARAM WireTaper is not a finite number"), and the section writes no
  cut. An empty text is named as "an empty text" in the message, as in
  the wire ISO post.
- G-EDM: a `WireTaper` that is no number is refused in `onParameter` with
  its own message ("PARAM WireTaper is not a finite number"), and
  `onSection` writes no cut. Before, a non-number taper became `NaN`, and
  `NaN !== 0` gave the message "is tapered", which names the wrong cause.
  One cause gives one message.
- The change is in `has()` itself, as in #4664. The positions and arc
  centres that `has()` also reads come from the stream parser as numbers,
  so no program changes: the script goldens of both posts are
  byte-identical.

**Why:** a post accepts only what it can state. A value that is no number
must not become a silent 0 in the program (safety floor: what a post
accepts).

**Dropped:**

- A strict check for the wire parameters only. It would keep the coercion
  for the other reads and give the scripts two meanings of "a number".
- Keeping the G-EDM "is tapered" message for a non-number taper. It is
  reached, but it tells the user to remove a taper that was never stated.

**Cost to change later:** a post script edit and its pins; no stream or
file format changes.
