## #4976 - 3D Pocket reads the tip arc only inside the flute

### 1. The band law takes the full radius over the flute length

**What was decided.** The band law of `tool_fit.rs` (#4739) reads the
corner arc of a ball or a bull nose only up to the flute length `f`. When
`f` is less than the corner radius `c`, each band whose top is over
`f - s` (`s` is the radial stock to leave) takes the full guard `r + s`.
The application lays the flute length of the judged cutter over
`Approach::tool_flute`, as it lays the corner radius over `tool_corner`.

**Why.** `Cutter::atoms` ends the arc at `min(c, f)` and puts the body
from `f` up. The law of #4739 read the arc up to `c`. So it found room for
a body that the verify judges wider. The level was cut, and the verify
then had to hold the post. Now the level is skipped and named in the
"skipped levels" note, as before #4774.

The full radius `r` stands for the body over the flute. For a shank as
wide as the tool this is exact. For a narrower shank it refuses room that
exists. It never finds room that does not exist. A shank wider than the
tool is not the concern of this law: the flat law does not read it
either, and the reach check of #1844 and the verify judge it.

The band that contains `f - s` takes the full guard for all its height.
So the law can refuse up to one band of room under `f - s`. It cannot
invent room.

**Dropped.**

- Refuse the tool when it is made (`tool_sanity`). A short ball is a
  legal tool for shallow work. A refusal would also stop old project
  files that have such a tool.
- Set `tool_corner` to 0 in the application when `f < c`. That gives the
  flat law, which is safe. But it drops the arc under the flute, and the
  rule would be in `generate.rs`, where no motion test can pin it.
- Pass the full cutter profile (shank bands, holder) to motion. That is a
  new dependency from motion to the sim types, for one number.
- Split the band at `f - s` for an exact bound. The gain is less than one
  band step (0.05 mm of guard radius, or 1/64 of the span).

### 2. A flute length that is negative or not a number is refused

`Pocket3DParams::validate` refuses a `tool_flute` that is negative or NaN,
by name. A flute of 0 is not refused: it gives the full guard at each
band, which is the flat law. `tool_sanity` already refuses a flute of 0
when a tool is made, so the new refusal does not reach a user's tool.
The default is infinite ("the arc is whole"), so each caller that does
not set the field keeps the law of #4739 with the same numbers.

**Cost to change.** `tool_flute` is a runtime field: the project file
does not store it and the parameter digest ignores it. A change of the
law changes no saved data.
