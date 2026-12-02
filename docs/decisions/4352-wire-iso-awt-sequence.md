## #4352 - Wire ISO AWT sequencing

Require thread and cut codes for automatic wire threading (AWT). Emit the
tip-disposal code at the existing cut sites when the machine supplies it.
The multi-openings example on page 2.38 uses thread and cut with no
separate tip-disposal command. [Charmilles ROBOFIL programming manual, Ver. H](https://www.scribd.com/document/459168666/FIX40-cc-SL-program-vH-en-pdf)

Count consecutive executable blocks that contain an M code without a G
code. Comments and blocks with only optional skip or sequence markers
leave the count intact. Address values can be literals, variables, or
expressions as shown on pages 5.4 and 5.5. Emit a standalone G90 before a
fourth such block. Page 1.6 gives the three-block limit. Page 2.12 defines
G90 as absolute mode and page 2.38 shows it on a block of its own.
Repeating the header's absolute mode without axis words adds no motion.
[Charmilles ROBOFIL programming manual, Ver. H](https://www.scribd.com/document/459168666/FIX40-cc-SL-program-vH-en-pdf)

A placeholder disposal code would require a workaround in machine files.
A separate G90 block preserves the machine code text and the order of
the machine functions and operator stops. An incremental post would need
to select its own separator and pin its own program tail.
