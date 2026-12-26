## #8281 - a WCS origin on a stock point follows the stock

**What was decided.** The issue's first proposal. A WCS origin placed on
one of the 27 points of the stock box (an Origin page cell while the page
anchors on the stock box, MCP `set_wcs` with a `stock_point` and no
offset, the Setups page's "From stock box" and MCP `place_setup_origin`
with `source: "stock_box"` (corner: low on each axis; centre: the middle),
and the sheet job's zero (its corner word and Z zero name one of the 27
points)) stores that point with the WCS: `schema::WcsStockAnchor` (the
stock entity and the min/centre/max index on X, Y and Z). Each command
that writes a stock box moves each origin anchored on that stock to the
same point of the new box, in the same undo step: `SetStock`, `MoveModel`
(a stock that follows the part), `AlignPartToSetup` (a re-fitted stock)
and `UpdateModel` (a re-import that rewrites a from-model stock). The
status line names each origin a command carried: one before/after check
(`wcs_origin_watch::OriginWatch`) compares each anchored origin and its
stock box, and appends "; G57 moved with the stock from X.. to X.." (the
posted word, not the entity name) for an origin that moved with a
changed stock, and "; G54 stayed: moved off its point" for one a stock
change left off its point. So Fit stock, Set stock, face to size, a part
move, turn or alignment (`AlignModelToZPlane`, the setup alignment verbs,
`SetSetupRelative`), a re-import, a linked-model reload, a repair, an
undo or redo of any of them, and any later stock writer all say it the
same way, with no per-command call to forget. The check sits in four
places, which together cover every path in the window that writes a
stock or a part's placement:
around each frame's batch of queued commands (so the Stock page's Fit,
which queues the drafted pose and then the fit, is named once, from
where the origin stood before the click), around each landed import
(a re-import, a linked-model reload), around each agent call through
the window's MCP host (the AI chat, an external MCP client,
`camcraft-cli --ui`), and around the AI chat's Undo Turn. Because the
status line is written over at the next click or agent call, the window
also keeps the last move as its own toast with the from and to, which
stays until it is closed or a later move replaces it. Each document
(tab) keeps its own notice and shows it again when switched back to; the
serial a closed notice is remembered by is unique across the app, so one
tab's close never hides another tab's notice. For every caller of an MCP tool (the MCP server, the
window's live bridge and a script's `cam.call`) the check sits in the one
tool dispatch (`mcp::tools::call`), so every tool's answer, `undo` and
`redo` included, lists the origins it carried in `origins_moved` (absent
when none; an open of another document names none). A headless camscript
(`camcraft-cli script`, `process`, `sim-job`, the exports) has no status
line: the script host takes the check around every `cam` verb, so the
run's log, which the CLI prints on stdout, names each carried origin with
its from and to (`cam.call("set_stock"): G54 moved with the stock from
.. to ..`), and a `cam.import` re-import's answer carries
`origins_moved` too. A script driving a window (`--ui script`) logs the
origins the window's answers name. The descriptions of `set_part_axes`, `lay_part_on_points` and
`lay_part_on_face` say that an anchored WCS moves with the re-fitted
stock. A
typed, picked, circle-centre or offset origin, and a cell on the model
bounds, has no anchor and stays where it is. A later placement that keeps
the origin on its anchored point (the Origin page's turns, the angle
fields' Apply, MCP `set_wcs` with that corner as `origin`) keeps the
anchor; any other placement ends it. An origin already on the stock
corner or centre with no anchor (typed there) still takes "From stock
box", which stores the anchor; the same placement again is refused as
"already holds that origin". A setup copied with `datum_from` keeps the
anchor on its own copied stock (`<name>/Stock`), so the copy follows its
stock and the source follows its own; a fixed source origin is copied
fixed. The undo of a setup delete or a WCS
delete brings the anchor back with the origin. The Origin page brackets
a compass cell only while the origin is on it (the live cell: for a stock cell the stored
anchor with the origin on its point, for a model-bounds cell the #7665
position match); before any cell placed the origin no cell is bracketed. The project file writes
the anchor as an optional `stock_anchor` key on the WCS row; a file
without the key opens with a fixed origin.

An anchored origin goes with the stock that its setup reads
(`wcs_follow_stock`, `goes_to`). That is the setup's own block
(`wcs_stock_anchor::counts`), or, for a setup that takes what an earlier
setup leaves (`from_previous`, picked, or by the #317 rule after a turn or
a link), the uncut block which that stock is cut from, as the setup holds
it. So:

- A change of a block that the setup does not read leaves its origin where
  it is, with no line about it, and the Origin page measures its cells on
  the material.
- A step that makes the setup take the carried stock puts the origin on the
  same point of that stock's block. Without this, a B block grown to 30 mm
  and then given up for the carried 20 mm stock left the origin at Z30, and
  the post cut 10 mm too deep.
- While it takes the carried stock, a change of the earlier setup's block,
  a move of the part and a turn carry the origin with that block.
- Back on its own stock, the origin goes onto the same point of that block as
  it is then, whether the block changed meanwhile or not. That is the rule for
  a block that the user states while the setup reads it, and the place where a
  click on the cell puts the origin.
- One exception, in the hold of the setup before it. There the own block can
  be larger than what stands there, and its corner is then off the material:
  B's block stated 30 mm high over the 20 mm that A leaves gives an origin at
  Z30, and a cut at Z18.5 is posted as Z-11.5, 10 mm too deep from the top that
  the operator touches. So when the corner is further off the block that stands there, on some
  axis, than the place where the user put the origin
  (`WcsStockAnchor::placed`, where it is without this change), the origin goes
  to that place. A return never ends further off than without this change.
  In another hold the own stock is a new block (#320), and the corner is right.

`placed` is an optional key of `stock_anchor` in the file, absent while the
origin stands there.

Each of these is in the undo step of the command that causes it, and is
named like any other carried origin. The same step can turn the block under a
fixture that stands still, and then the operation on it asks for a check
(#8877): the note and the origin belong to that one undo step, and each is said
one time. An origin that is not on the point of
the stock its setup reads stays. The question is asked on the setup as the
command leaves it (`setup_rehold::Rehold`), because the source changes in
many ways: the pick, a turn of either setup, a link, the end of a link, a link
to another setup, a deleted setup. An undo and a redo write back what the
step stored; a file stores the origin with the anchor. The setup order cannot
change it (`ReorderSetup` refuses a move that would), and a new setup comes
last. `the_writers_of_the_stock_choice_are_known` lists the places that write
what the choice is read from, so a new one has to be looked at.

A WCS that two setups place follows only a block that both read. A datum
copy of a setup whose anchor does not count is a fixed origin. A setup with
its own stock in the same hold still follows it: a stock stated for a setup
is the user's word (#320), and it is the box the page and MCP measure its
corners on.

A stock that is only proposed (`stock_proposal`) goes to the parts with no
click, and an origin anchored on it goes along, to the place where a click on
that cell puts it. That is no undo step, as the proposal is none: it is a
function of the parts, so the undo that puts a part back puts the block and
its origin back. Nothing generates or posts from a proposal; "Use this stock"
states the block with the origin on it. Where the WCS refuses the move (a
rotary pivot pushed out of range), the block still goes to the parts, the
origin stays, and the status line says so. The words about an origin
(`State::tell_moved_origins`) look at the proposal first, so that a click that
moves a part, and then the proposal, names one move.

`face_to_size` with a new stock is another exception: its Z values are
program Z, measured from the origin as it stands, and it places the new
box from them. An anchored origin that the new box would move along Z
stays where it is and drops its anchor in the same undo step, so the post
writes the final Z the user typed; the answer names it in
`origins_fixed`, and the Stock page's status line says "G54 kept where it
is (program Z holds); click a cell to place it on the new stock"; the
page then brackets no cell, since the origin is off the new box's point.
A move in X and Y only (the box changes size, the top
stays) goes ahead, and is named like any other carried origin (status
line and `origins_moved`).

**Why.** The operator touches off on the corner that was chosen, not on a
coordinate. A stored fixed point posts the part in the wrong place after a
stock change, with no word (the issue's 28 mm). Following the point keeps
the program true without a new question for the user.

**Considered and dropped.**
- The second proposal, a fixed origin plus an Issues row before the post
  ("Move it" / "Keep it"). It asks the user each time and keeps a known
  wrong post possible. It stays open as a choice for the maintainer.
- Inferring the anchor at stock-change time from "the origin is on a
  corner of the old box", without storing it. A typed origin that sits on
  a corner by chance would then move. The stored anchor is explicit; the
  move still checks that the origin is on the anchored point of the old
  box, so an origin that something else moved stays.
- A project version step. The key is additive: an older CamCraft that
  ignores it keeps the stored origin, which is the behaviour before this
  change.

**Considered and dropped (review round).**
- Letting `face_to_size` move the origin and computing the heights after
  the move. The typed numbers would then mean another place than the
  origin the user typed them against (typed final Z -1, posted Z-2).
- Clearing the anchor, with a status line, on a part move, an alignment
  or a re-import. Carrying it keeps the operator's corner true, as for
  `SetStock`, and the commands already list the stock they carry.
- A status call in each command's handler (round 2). Fit stock and an
  XY-only face to size were missed that way and moved G54 with no word;
  one check in the drain covers every path, also ones added later.
- A watch around each queued command (round 3). The Stock page's Fit
  queues two commands in one frame, and the second one's status replaced
  the first one's note, so a draft equal to the fit box moved G54 with no
  word; one watch over the batch names the net move. Making Fit one
  command was the other way; the batch watch is the smaller change and
  covers any later two-command click too.
- An `origins_moved` key added tool by tool (round 3). Ten tools and
  undo/redo were missed; the key now comes from the dispatch.
- The key added in the MCP server's `tools/call` only (round 4). A
  script's `cam.call` reaches the tools without the server, so a headless
  script moved G54 with no word; the key now comes from the tool
  dispatch every caller shares, and the script host logs the move.
- The note on the status line alone (round 4). An agent's next call
  (even a read) writes the status over within a frame; the origin toast
  keeps the words until the person closes it.
- A notice serial counted per document (round 5). The toast keeps a
  closed notice's serial under one id for the app, so a new document's
  first move (serial 1 again) stayed hidden after another document's
  first notice was closed; the serial is now unique across the app.

- Checking only the writers of a stock (round 7). The Setups page's
  "From stock box", MCP `place_setup_origin` from the stock box, a
  `datum_from` copy and the sheet job put an origin on a stock point with
  no anchor, so it stayed behind with no word. Every writer of an origin
  was checked the same way; each that puts or copies an origin on a stock
  point stores the anchor.

- Asking which stock the setup reads only when the origin is placed
  (review of `a5ca811feb`). An anchor stored on the own block, then
  `from_previous`, then a change of that block moved the origin by 10 mm
  with the material standing still, and the post cut 10 mm too deep.
- Dropping the anchor in `SetSetupStockSource`. The other ways to a
  carried stock would keep it, and a return to the own stock would not
  follow.

- Leaving the origin alone in a turn that ends on the carried stock. With
  both blocks grown before the turn it was 10 mm further off the turned
  material than the origin that never followed.
- Fixing the origin after it went onto the carried stock. A later change of
  the earlier setup's block then left it further off than the origin that
  never followed, in some cases.
- Putting the origin back to where the user first placed it when the own
  block is given up. After a part move that carried part, stock and origin
  that place is wrong, and the origin had been right.
- Leaving the origins alone at the end of a link (pre-read of `b55a3d6068`).
  The setup then reads its own block again with the origin still on the earlier
  setup's: 10 mm too deep after that block grew by 10 mm.
- Remembering the point that the origin left on its own block (`left`), and
  going back there. After a part move, and then a block stated anew where the
  first one was, that point was on neither block (72 of 7980 sequences were
  worse than `main`).
- Going back to where the user first placed it each time the own block changed
  while it was not read. B's block 120 long, then 100, then 98 while it was not
  read, gave X-10, the corner of the block that is gone, with the edge at X1
  (pre-read of `093658665c`).
- Going onto the corner of the own block each time, with no key in the file.
  A block stated larger than what stands there then takes the origin off the
  material, where `main` leaves it on it.
- Leaving an anchored origin where it is while only the proposal changes, as
  `main` does. The user clicked a corner of the block that the page shows, and
  "Use this stock" would then state a block with the origin off that corner.
- Watching each queued command (merge of `main` 78503845ff, whose queue calls
  the window's one `run`). The Stock page's Fit was named twice, the second
  time from the draft's corner. The drain watches its whole batch, and its
  queue calls `run_queued`, which does not watch.
- One question for each member of a model group that moves. The answer for
  the stock of one member wrote over the answer for another; the group asks
  once, for all of its stocks.

**Not covered here.** A model-bounds anchor (following a moved model) is
not stored. A corner anchor on a cylinder goes to the corner of its
bounding box, which lies in the air; the status line says "the corner of
the cylinder's bounds" (edge-finding on the bounds gives that point).
A setup that takes over an earlier setup's stock reads its corners from
the material that is left (#8438); an origin placed on such a corner is
placed there and stays fixed, because that material is no stock box an
anchor could follow. The Issues row of #8438 names a zero that is off the
material.

**Cost to change later.** Small: the anchor is one optional component and
one optional file key; removing it returns every origin to a fixed point.
