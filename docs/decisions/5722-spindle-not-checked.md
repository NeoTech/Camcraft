## #5722 - A part-in-spindle program says what was not checked

- Decided: add one line to the post gate's not-judged text for each program with an active part-in-spindle setup that has an unsuppressed operation. It names the setup, the collet nose and the other table tools, and it says that this is not a pass. It blocks nothing.
- Why: the maintainer chose a visible not-checked line, with the missing check as a known issue. The not-judged text already reaches the post result, the verify result and the G-code viewer.
- Dropped: a blocking refusal (it would remove the mode), a warning in the NC text (it changes posted G-code), and the collision check itself (#3408).
- Dropped: the line in the setup sheet and in the MCP document preview. Neither shows any not-judged line today.
- Note: a program over several mounts carries the document's not-judged text in each file, as for the other lines. The line names the setup.
