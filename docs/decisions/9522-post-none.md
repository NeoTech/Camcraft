## #9522 - camcraft-sim check: a program that no CamCraft post wrote

**Recommended default, taken unattended** (AGENTS.md "Autonomous Work
Law"). The maintainer can overturn each point below.

- **`--post none` is the word of the caller** that no CamCraft post wrote
  the program. The post check then has no post to compare with. Its line
  is a note, and the run can end with exit code 0.
- **A note, not a PASS.** Nothing was compared, and a PASS line would say
  that the check ran. The note says in capital letters what is not
  compared, as the note of a sim job does for the part model and the
  planned toolpaths (`docs/decisions/2588-check-from-job.md`).
- **With `--dialect` and no `--post` the line stays NOT JUDGED.** The
  check does not guess that the program has no post. The line names the
  new word, and its first words are the same as before.
- **The word needs `--dialect`.** No file name gives the dialect of such a
  program.
- **The word is refused with a post file**, because the two say opposite
  things. Two post files are not refused: the last one is read, as before.
- **A post that is given is always judged.** A caller that builds the
  arguments in code can state the word and a post. The post check then
  runs on that post: the word never hides a check that can run.
- **`none` is not read as a file.** A post file with that name is given as
  `./none`.
- **The help text of exit code 0 names each input** that each run needs:
  `--start`, `--machine`, a `--wcs` for each work offset of the program
  and `--post`; and, with no `--job`, `--fixture` or `--no-fixture` and
  the flute and the holder of each tool. A test takes each of them out of
  a run that ends with exit code 0, and each such run ends with exit code
  3. Other NOT JUDGED lines come from the program or from the machine
  file, and each line names what its check needs.
- **Not changed:** a run with a post file. The window
  (`camcraft-sim-window`) reads the same arguments, so it shows the same
  lines.
