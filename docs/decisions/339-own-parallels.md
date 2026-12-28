## #339 - The user's own parallels

**Decided**

- The list of pairs is in the file of the user's fixtures (`fixtures.camfixtures`), version 4.
  A file without a list, and without a set-up that keeps a chosen pair, keeps the version that
  it had. A reader of an older version refuses version 4 as a whole.
- Until the first save the list shows an example of 14 pairs, 14 to 50 mm high and 8 mm thick.
  An empty list that the user saved stays empty.
- Each choice, on the vise and in "Add accessory…" and over MCP, is one `RaiseInVise`. It is
  the only step that puts a pair under the stock of a vise where CamCraft has one already.
- "The user chose these bars" is a part of the mark that says whose the pair is
  (`vise_print::Fit::Steel`, the optional key `chosen`). A typed height takes it away. A move, a
  resize by hand or an import ends the whole mark, as before.
- A chosen pair can leave the stock under the jaw tops, as the vise floor does. The jaws must
  hold 1 mm at least, the edge that the seat check has. More than that is no reason for a word:
  jaws with teeth hold 3 mm well.

**Why**

- The document must describe the same steel when the list changes, or on another machine: the
  sizes are in the project, and the list is only the way to choose.
- One step for all doors gives one check: the setup is judged as a whole before it changes.

**Dropped**

- A second mark on the fixture for "fixed height". The mark of the owner is there, and two marks
  can disagree.
- The list in the preferences file: it has no guard against two windows that save.
- A move of the vise at each stock edit when the user placed that vise. The rule of #788 stays.

**Cost of a change later**: the key `chosen` and version 4 of the file must be read further.
