## #5315 - Haas classic TR210 A/B air-cut kit

**Decided (unattended):**
- The kit is `docs/tester-kits/haas-classic-tr210-airtest/`: README, the machine file `haas-vf5-tr210-classic.mch`, and the golden `air_cut_tr210.nc`. The program is made by `crates/post/tests/script_rotary/ab_air_cut_kit.rs`: it builds a stream (tool tip and tool axis in the part's frame) from the reporter's numbers, posts it with the Haas post (`airTest`, classic control) and compares it with the golden.
- The test checks the posted words with its own forward model (the one of the reporter's real-machine program): the gap of 0.5 mm over the ball's point at every block end (0.003 mm) and at the middle of every block (0.01 mm). A second test shows that the check sees +A or +B turned the other way.
- The unproven values (A axis height 3.2 mm, A axis Y, the turn of +A and +B) are constants at the top of the test, at the values of the account and the drawing. They are marked UNPROVEN in the README and in the test. Changing one means `WRITE_GOLDEN=1` and reading the diff.
- The Z word is the spindle's gauge line (airTest writes no G43). `BELOW_GAUGE_LINE` is 0 for a bare spindle. The README says not to run the program with a probe in the spindle as it stands.

**Why:** #5313 is merged, so the post turns A and B together on a trunnion through its non-RTCP pass; the kit tests that pass against an independent model. The numbers are in the comments of #5315.

**Dropped or left for later:**
- A `.camproj`: no CamCraft operation holds a gap above one point while the table turns. The other kits are made through app commands; this one posts a stream.
- Shipping the machine file in `assets/machines/` and registering it: the numbers are unproven, and a shipped machine would carry them to users. It stays in the kit folder.
- Parameters outside the test (a command, an MCP tool, a screen): not asked for the kit.
- The reporter's path stopped B at 359 and ran 788 blocks; this path ends B at 360 and has 498 G1 blocks. The post ends the program with `G0 A0. B0.`, which turns B back one whole turn from 360; this is stated in the README (finding on the post: it homes B by the plain word, not by the shortest way).
- The `G93` F word is the post's, from the machine file's axis rates (made-up round numbers). The real run's feed (6 blocks a second at 100 per cent) is not reproduced.
- A real-machine run: none has been done with this program.

**Cost to change later:** a different ball, standoff or path is a constant and a new golden. A shipped machine file adds a row to the machine list and its tests.
