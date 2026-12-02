## #3143 - Embed the indexed example model without a source link

The fixture generator reads the checked-in OBJ and imports its bytes under
its filename. The app embeds the same mesh and derives the same model name.
Opening the OBJ by path records the checkout path in the project. A relative
source link would still depend on the process working directory. Importing by
bytes makes the project portable without changing how other projects resolve
their source links. The generator can still take geometry updates from the OBJ.

The earlier A-axis feed, travel, chain order, and machine post differences
were picked up by the fixture refresh in `776770e2e712`. The example still
loads its built-in machine and selects the named Tormach PathPilot post. The
portability fix keeps those inputs and the posted program.
