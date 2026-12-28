## #7054 - Posted programs in the Browser, each with a page (flow slices 28, 46, 47a)

**Decided.** After a post the Browser has one row for each file that was
written, after the last setup that the file holds. A click shows that program
on the Program page (band, find field, listing, Close, "Post again...") and in
the G-code window. Each row has its own word:

- "Out of date": an input of its own setups moved (`app::program_print`, a quick
  test), or a post now writes another text or is refused, or the machine file or
  the post script of the program changed on disk.
- "Posted": the document is the one of the post, or a post of this very document
  gives the same text. That post runs in the background with nothing written,
  1.5 seconds after the last change, on a copy of the document.
- "Not checked": the document moved and nobody compared the text yet.

The quick test alone never says "Posted": an input that it does not know would
leave an old program at the machine. So the quick test may miss an input and the
word is still true.

**The Post window** lists the programs while a post writes more than one file,
each with its word and "Post only this". The whole document is judged as for
"Post", and only the chosen file is written: the same name and the same bytes
as in a full post. A refusal in one program holds each of them. Whether a held
program may stop alone, without the others, is a change of a safety rule and
waits for the owner.

**One changed value.** A post no longer opens the G-code window by itself
(`post_file::OPEN_WINDOW_AFTER_POST`, one switch). It selects the program row and
its page; the page has "Open in window". The window covered the Browser in the
walk of 23 Dec. An owner decision is open on this switch.

**In memory only.** A New or an Open drops the programs, as before. No project
file key. One file for each operation keeps one row, the first file.

**Not here.** The quick test reads no stock-standing input yet and no tool
number by setup (the files for them are not on main); the comparison of the text
covers both. The lines for the machine, the work zero and the tools in the Post
window wait for the setup checklist.

**Cost to change later.** Low: view state, no file key.
