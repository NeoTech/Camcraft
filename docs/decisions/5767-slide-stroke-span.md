## #5767 - A machine file can state the length of a slide, and the span of a program is judged against it

**What was decided.** An axis part of a `.mch` file can state `"stroke"`: the
physical length of a linear slide, in mm (`AxisLimits.stroke`). Where it is
stated, the machine check judges the span (greatest minus least position) that
all moves of one set-up reach along the axis, rapids and arc bulges included.
A span above the stroke is a finding, and the post is held as for each other
machine finding. A program that fits gets a note: the file does not say where
the preset stands on the slide, so the control must be checked. The Picomax
55 file states X 500, Y 255 and Z 147 mm, the values that its description
already names from the manual (141-49-07-E).

**Cause.** `travel` is `-L..L` about the work origin, because the file cannot
know the preset. The check judged each position alone. A path from X-300 to
X+300 has both ends inside `-500..500`, but needs 600 mm of a 500 mm slide.
Before this change the document check of such a face gave no finding (the
test `picomax_span` read an empty list).

**Where the span is read.** One set-up is one work origin. The document check
groups the operations by setup (`check_ops`). The check of an NC program groups
its sections by their frame (origin and flip), so a tool change inside one
set-up does not split the span. Operations of a lathe slide that the posted
path judges are left out, as for `travel`.

**Why an explicit field.** The `-L..L` writing follows one rule in all shipped
files, but a file for a machine whose origin sits in the middle of the slide
would then be refused for valid programs. A field that the file states, from
a public source, cannot refuse a program on a guess. A file that does not
state it judges no span, as before.

**Measured.** The new tests refuse a face 600 mm wide on the Picomax (check,
verification report and post), pass a face 400 mm wide, refuse the same span
in an NC program on its first line, and read no span on a machine without a
stroke. The same document gives an empty finding list with the strokes taken
out of the file.

**Limits.** Only the Picomax file states a stroke. The other 68 machine files
follow the `-L..L` rule and judge no span yet: a follow-up issue lists them,
and each needs its own public source. Spans are judged per set-up on the
world path of the document; the pattern copies (`posting_pattern`) and the
simulation viewer (`simview`) do not judge the span. The note does not block
the post. The span check maps the toolpath X, Y and Z to the machine axes by name, as the travel
check does. This holds for a 3-axis mill. A tilt or rotary machine that states a stroke
needs a check of that mapping first. A `stroke` on a rotary axis refuses the file by name.

**Considered and dropped.** To derive the stroke from `-L..L` for each file:
it changes each machine at once and refuses programs on a convention, not on
a stated length. To judge the span of the whole program, not of each set-up:
two set-ups can have two presets, so their spans do not add.
