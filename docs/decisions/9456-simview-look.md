## #9456 - simview window: the look and the layout of CamCraft

**Recommended default, taken unattended** (AGENTS.md "Autonomous Work
Law"). The maintainer can overturn each point below. The issue has the
slices; each slice adds its choices here.

## Slice 1: the look

- **The palettes and the fonts come from SolidCraft**: `solidcraft-theme`
  (the dark and the light tokens) and `solidcraft-look` (IBM Plex Sans and
  Mono). They are the look of CamCraft (`docs/decisions/853-part2-kit-fonts.md`).
  Both are at the revision of `crates/ui`, and were in the lock file. The
  licence record is `RECOMMENDED.md`, #655.
- **No edge between our crates.** `docs/decisions/2587-simview-window.md`
  dropped `camcraft-ui-kit`, since the edge changes the crate reach that
  `xtask/` pins. The two SolidCraft crates need no such change. The window
  uses no colour of `camcraft-ui-kit`, so a CamCraft theme file does not
  change it.
- **Only with the feature `window`.** `camcraft-sim`, its default build and
  the release packages do not change.
- **No SolidCraft icon.** `solidcraft-look` has the interface icons as data.
  The window installs the fonts only, and no icon table.
- **The theme of the system**, also when it changes while the window is
  open; dark when the system names none. There is no setting for it yet.
- **Colours of a finding.** FAIL is the palette's `form_error`, NOT JUDGED
  its `surface_ink`, and weak text its `text_dim`. The palette's `warning` is
  2.4:1 on the light panel, so it is not used. A test measures each text at
  4.5:1 or more in the two themes. On a selected row all text has the ink of
  a selection. A contrast does not say which colour it is, so a second test
  holds each of these colours in the two themes.
- **Font sizes.** Each theme takes the sizes of its own palette. The two
  palettes have the same sizes at this revision.
- **The ground of the 3D view** is the viewport colour of the palette, not
  the colour of a field.

## Slice 2: the layout

- **The 3D view is the middle of the window**, and it is large. The NC
  listing is a column at its right, with the line of the playhead and the
  file name in its head. A status bar is below the two. The top panel with
  the result and the side panel with the findings are gone.
- **Cards over the view.** The place of the tool (upper left), the eye
  (upper right) and the playhead (the middle of the lower edge) are cards on
  the picture. A card has the fill of a panel, so each ink of the look reads
  on it at 4.5:1. No text is on the picture itself: what the view says of
  its picture ("Still cutting", a machine that does not pose) is in a card
  of notes below the card of the eye.
- **The cards are in the layer of the view**, not in areas of their own. An
  egui area does a hidden first pass and can ask for the frame again; the
  playhead and a click would then run two times in one frame. Each card
  takes the pointer: a drag or a scroll on a card does not turn the eye.
- **Each card has an id of its own.** egui gives a control an id from the
  count of the controls before it. The card of the notes comes and goes,
  and the text under the playhead takes one row or two. With an id of its
  own for each card, and one scope for that text, a control keeps its id.
  Thus it keeps the focus of the keyboard and a drag of the pointer.
- **No card lies on another**, from the least size of the window up. The
  cards of the left side are the tool, the findings and the result button.
  The cards of the right side are the eye and the notes. The card of the
  notes has the width that the left side leaves. The result button is at
  the left of the card of the playhead only where the open findings have
  room there also. In each narrower view it is over that card.
- **The result is a button** at the lower left: the check's own result line
  without its words in brackets, and the counts of FAIL and NOT JUDGED. It
  opens and closes the card of the findings, which has the full result
  line. The card is open at the start only for a failed check, at its first
  failure. For each other result the view stays free. The button shows the
  result in its colour and in words, so a NOT JUDGED does not look like a
  pass (`docs/decisions/2587-simview-window.md`).
- **The card of the findings keeps its height.** It names the file, not the
  path: the head of the listing has the path. The result line has letters
  of the same size as the other lines, so that it takes two rows at most.
  Where the card is low, the rows give way first, to one row. Then the
  selected message gives way, to 48 points, and it scrolls. A head that is
  higher than the room that is left scrolls also.
- **A program with no 3D playback** has the refusal and the findings, in
  full, in the place of the view.
- **The card of the tool** shows the tip in the work offset of the move, in
  mm, with the tool and the feed of the move. A program in inches is shown
  in mm also: the model of the program has mm only, and the status bar
  names the unit. A feed and a diameter have three decimal places at most.
  The feed is the word of the program, not a time. The spindle speed is not
  shown: the model of the program does not have it yet.
- **The words of #2587 stay.** "not machine time" is in the card of the
  playhead. "Material only, not a check", the size of a cell and the
  machine sentence are in the status bar, with each warning before them.
- **The status bar names** the unit (mm), the work offset at the playhead,
  the control (the `--dialect`, else the post file) and the machine file. It
  shows only what the caller stated, and no result.
- **The view comes before the listing in the order of the Tab key**, so that
  the keys reach its controls before the many lines of the program. The
  view takes the place that the listing left at the last frame. While the
  edge of the listing is dragged, a strip between the two is in no pane for
  one frame. The window paints the colour of a panel under the two panes,
  so the strip has that colour.
- **Each control has a role and a name for a screen reader.** The result
  button has the full result line, the two counts and what a click does.
  The slider, each speed, each row of the card of the tool and each name of
  the status bar say what they are. A card is not a group of its own.
- **Text buttons stay** in this slice. The top bar, the ribbon and the icons
  are slice 3; the tool list is slice 4.
- **The least size** of the window is 760 by 560 points. At this size the
  cards of the left side fit under each other also for a part at an A
  index, which has one more row in the card of the tool and two rows under
  the playhead. A view with less room than 200 by 160 points inside its
  edge has the picture alone, with no card: a card that does not fit would
  hide the picture.
- **A name in the status bar is at most 180 points wide.** A longer name
  ends in an ellipsis, so that a long file name leaves room for the
  sentences. The pointer shows what the name is, and then the name in full.
  egui has a text of its own for a cut name. It comes before each other
  text, and a screen reader would get it in the place of what the name is.
  So it is off, here and in the head of the listing.

## Slice 3: the top bar, the ribbon, the view cube and the path

- **The top bar** has the ground and the ink of an app bar of the palette.
  It shows the name of the program and the file that the window shows: the
  name of the file, cut where it is too long, and the pointer shows the
  path. The file name moved here from the head of the listing. The bar is
  there also while the check runs and when it did not run. It shows no
  result: the check has it.
- **The ribbon** is under the top bar, on the fill of a panel. A button has
  an icon over its name, and the buttons are in named groups: "Show"
  (Toolpath, Machine, Findings) and "View" (Fit view). A switch that is on
  has the ground and the ink of a selection, the pair that a selected row
  has, so its text reads at 4.5:1. The state is in the role of the button
  for a screen reader also. A switch shows its new state in the frame of
  the click, and so does what it turns on or off: the user waits for no
  later frame.
- **A switch that is on has a frame.** The ground of a selection reads at
  about 1.2:1 on the ribbon in the light theme and at about 1.5:1 in the
  dark theme, so the ground alone does not show the state. The frame is 1
  point wide, in the ink of the selection, and it reads at 3:1 or more on
  the ribbon and on the ground of the switch (WCAG 2.1, success criterion
  1.4.11). The frame of the focus is 2 points inside the edge of the
  button, so a gap of 1 point is between the two frames: a switch with
  the focus shows its state also.
- **A click on the switch of the findings has the last word.** A finding
  that is selected opens the findings at its row. In a view with no room
  for a card the finding waits for the card. A click on the switch then
  closes the findings, and the finding does not open them again.
- **A key to the lines of the path** is the last group of the ribbon, "Path
  lines": a sample of a feed and a sample of a rapid in the pens of the
  path, each with its name. The feed line is green in each result of the
  check, so the key says what the two lines are, and the text under the
  pointer says that the path is not a result of the check. A screen reader
  gets the two in words. The key is there while the path is shown.
- **No ribbon without a 3D view.** While the check runs, when it did not
  run, and for a program with no 3D playback, the ribbon is not shown: each
  of its buttons changes the view. A machine that is not drawn has no
  switch, as before.
- **The switch of the findings and the result button are one state.** The
  result button stays in the view: it is the result, in words and in its
  colour. "Fit view" and the switch of the machine moved from the card of
  the eye to the ribbon.
- **Our own line icons.** An icon is a small set of lines in a box of 24 by
  24, in the source of the ribbon: a path that goes up and down, a column
  over a table, the rows of a list, the corners of a frame. Slice 1 installs
  no icon table of SolidCraft, and this slice does not change that.
- **The view cube** takes the place of the card of the eye. It stands in
  the eye as the work frame does, with Z up: "Front" is the face to -Y and
  "Right" is the face to +X. A click on a face looks at that face, a drag
  turns the eye, and the arrow keys turn the eye to the next face. The
  space bar and the Enter key have no place on the cube: they look at the
  face that is turned most to the eye, so the cube is a button for the keys
  also. "Top" and "Bottom" have X to the right. The eye stops short of
  straight down, where an orbit stops also. The cube turns the eye only:
  the point that the eye looks at and the distance do not change. A face
  has its name when it is turned to the eye enough for the name to read,
  and only where the name is on the face in full: the part of a name
  beside its face would be on the ground of the cube, where its ink does
  not read. A screen reader gets the names of the faces that the eye has,
  the nearest first. The cube shows the new eye in the frame that turns
  it, and asks for the next frame, which gives the picture that eye. The
  cube is a parallel projection, and the picture has perspective.
- **The path of the tool** is drawn over the picture and under the tool,
  from the eye of the picture. A feed is a whole line and a rapid is a
  dashed line, so the kind of a move does not depend on a colour alone. The
  two colours are those of CamCraft's toolpath on a dark ground, in the two
  themes: each line has a dark line under it, as the outline of the tool
  and the edges of the machine have. The dark line is wider than its line
  by 1.5 points or more. The dark line under a rapid is dashed
  as the rapid is, so a rapid is a dashed line on a light ground also. A
  colour names a kind of move. No colour of the view means good or bad.
- **Each line reads at 3:1 or more on the dark line under it** (WCAG 2.1,
  success criterion 1.4.11), at each stage, for a feed and for a rapid, on
  the ground of the view in each theme, on the lightest grey of the stock
  and on white. So each line has its full colour: a faint line of a move to
  come did not read on a light ground.
- **Three stages by whole moves, by the width of the line.** A move to come
  has a line of 1 point, a move that is done has a line of 2 points, and
  the move at the playhead has a line of 3 points. The move at the playhead
  is not cut in two at the tool. A move with no length has no line.
- **The path is on the part as it stands at the playhead.** A move that was
  made at another A index turns with the part, as the cut that it made
  does.
- **At most 6000 chords.** An arc has one chord for each 7.5 degrees. A
  program with more chords shows the moves about the playhead, half of them
  before it and half after it, and the card of notes says which moves they
  are. The lines are cut at the edge of the view. A path with very many
  dashes has longer dashes. The path is made again only when the move of
  the playhead, the eye or the place of the view changes. The playback
  counts the paths that it makes, so a test holds that a window at rest
  makes none.
- **The path judges nothing.** It shows where the tool goes. The tool and
  its path show through the stock, and the status bar says so.
- **The Tab key** reaches the ribbon first, then the view and its cube, then
  the cards, then the listing.
- **The least size** of the window is 760 by 640 points. A screen of 1920
  by 1080 pixels at a scale of 150 % has 1280 by 720 points, and a window
  that fills it has about 640 points of height under its title bar and
  over the task bar. From this size up no card of the view lies on
  another, also with the top bar (36 points) and the ribbon (72 points)
  over the view. A lower window has less room than the cards need: the
  card of the findings then lies on the card of the tool, as slice 2 has it
  below its least size.
- **The notes of the view scroll** where they are higher than their room.
  Their card stays under the view cube, and over the result button and the
  card of the playhead. One row of the notes shows at the least. At the
  least size of the window the notes of today have room.
- **The text under the pointer is for the pointer.** The keys of the view
  cube, what a switch does and the path of the file are also what a screen
  reader gets of each control. egui shows no such text for the focus of
  the keys alone. A place that shows it for a user of the keys who sees
  the window is not in this slice.
- **The program makes its window with `Window::open`**, which gives the
  look and makes the window. Before, the program had a call of its own for
  the look, and no test saw the loss of that call (a note of the review of
  slice 1). A test holds that an opened window has the look. A test of the
  program itself needs a display.
- **The notes of the view are measured in each run.** The contrast test
  reads the first frame of the 3D view also. The view asks for its first
  picture in that frame, so the note "Drawing the stock..." is there in
  each run. No input of a test loses a thread of the picture, so the note
  of a playback that stopped is not painted in a test: the test measures
  its ink, the ink of a failure, on the ground of the card of the notes
  (a note of the review of slice 1).
- **The size check and the two palettes** (a note of the review of slice
  1). The two palettes have the same sizes at this revision, so no test
  can tell from which palette a theme took its sizes. The test compares
  each theme with its own palette: it is red when a palette gets a size
  of its own and the look does not follow.
- **Not in this slice:** a switch for the rapids alone, a click on the path
  that moves the playhead, and a setting for the colours. The tool list is
  slice 4.

## Slice 4: the tool list and its pop-up

- **The slice shows the tools, and it changes none.** A tool is stated with
  `--tools` or in the job. To edit a tool in the window needs a model of
  the setup that the window can change and check again. That model comes with
  the setup page (#9040), so the edit moves to slice 5. The pop-up says how
  to change a tool today.
- **The list is under the listing**, in the same pane: each tool that the
  caller or the job stated, by T number, with its diameter and its end. A
  tool that no move uses is in the list also, with the words "not used". The
  head has the two counts.
- **The sizes are those that the checks read.** The window reads the inputs
  one time for the list and for the playback. The list judges nothing, and no
  check reads it. The whole length is the length to the gauge line of #9060.
- **The tool of the playhead** has the mark and the frame that the line of
  the playhead has in the listing. The state does not depend on a colour.
- **At most four rows show**, and more tools scroll, so that the listing
  keeps its room. The tool of the playhead comes into view when it changes.
- **A row opens a pop-up over the window.** The playback pauses, since the
  pop-up is over the view. The button "Close", the Escape key and a click
  beside the pop-up close it. The focus goes to "Close" when the pop-up
  opens, and back to the row when it closes. The button has the frame of the
  focus that a button of the ribbon has.
- **The drawing is to scale**: the cutter with its end, the shank, the
  holder and the gauge line. A job states the segments of a holder, and
  each one is drawn as the holder law reads it: a cylinder of its larger
  diameter. A tool with no flute length has no known height of its parts, so
  its cutter alone is drawn with an open top, and the drawing says that the
  length is not stated. Slanted lines mark the flutes, so the cutting part
  is not only a name. The gauge line goes past the holder at each side. The
  edge of each part has its line in the middle, so equal diameters look
  equal.
- **An end that is not stated** is cut as a flat end (#9519), and the pop-up
  says both. A job states the corner radius of each tool, so its flat end is
  stated.
- **A probe is not a flat end.** A probe cuts nothing, so the pop-up says "Probe: yes" there.
- **"Not stated" is a value.** A size that is not stated is not left out and
  not guessed. A check that needs it says NOT JUDGED, and the pop-up says so.
- **The Tab key** reaches the few tools before the many lines of the program.
- **Not in this slice:** the edit of a tool, and the name that a job gives a
  tool.
