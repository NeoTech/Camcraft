# Extended work offsets in the G-code reader (#9044)

`G154 P1` to `P99` (Haas) and `G54.1 P1` to `P300` (FANUC) select a work
offset. They say where the part stands, so they are read with an origin of
their own. They are never read as `G54`.

## The type

`WorkOffset` has two more values, `G154(n)` and `G54p1(n)`. It prints the word
of the control, so a message says `G154 P3`. Before, each message made a word
from a number (`G` + 53 + n). `number()` goes on after 6: extended offset 1 is
7, as `haas.cps` counts.

The dialect says which word the control has (`Dialect::extended_offsets`). All
other dialects refuse both words. FANUC sells the extended offsets as an option
with 48 or 300 places. The reader permits 300, because a program does not say
which option the machine has.

## The P word

`P` has one owner on a block. A block with `G154` or `G54.1` and a dwell,
`G10`, `G64` or a canned cycle is refused. So is a block with a passive M code
(`--passive-m`): `P` can be a word of that code (`M19 P90`). A missing `P` is refused too: the
reader does not guess offset 1.

## The origin

- `ReferencePositions::extended_origins` has the origins, and `set_origin` puts
  a value in the right place.
- `camcraft-sim check` takes `--wcs G154P3=x,y,z` or `--wcs "G154 P3=x,y,z"`. A
  word that the dialect does not have is refused.
- An offset with no origin is unknown, as `G55` is: the check names its lines
  as not judged.
- A sim job (`--job`) can state an extended offset.
- The MCP tool `simulate_gcode` reads the offset of the setup in the words of
  the dialect: offset 7 is `G154 P1` for `haas`. After `G59` it compares the
  words, not the numbers, as posts do not count alike: offset 16 is `G154 P10`
  from `haas.cps` and `G54.1 P16` from `tormach.cps`.

## Not read

- `G10 L20`, which writes an extended offset from the program. It is refused
  by name, so no wrong origin is used.
- `G54.1 P` in the LinuxCNC and Tormach dialects. There, `P1` to `P9` are
  `G54` to `G59.3`, so the numbers are different.
- `G110` to `G129`, the older Haas words for `G154 P1` to `P20`.
- The read-back plan of a posted program still states offsets 1 to 6 only.
