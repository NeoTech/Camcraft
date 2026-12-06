## #5741 - The timeline names its connectors; a truncated replay says so on its own line

**What was decided.**

- `sim::Script` gets `connectors: Vec<usize>`: the `segs` indices of the
  connector rapids that the builder puts between programs, in ascending
  order. The builder writes the index when it pushes the connector.
  `play_head::progress` copies the fact into a new `Progress::connector`
  field. `PlayIndex::index_at` and `PlayIndex::position_at` read that
  field. They no longer infer a connector from `span == moves + 1`.
- A truncated op's prefix ends at its last kept move. At or past the
  kept end `segs_done == span`, so the index is the count of kept moves
  and the fraction is 0. When only the connector of an op fits, the
  index stays at the op's first move, with no partial cut. No other
  rule changed: both stops (the segment cap and the finite-time stop)
  meet the same table.
- The builder body moves into `script_capped(ops, tr, cap)` (crate-private).
  `script` calls it with `MAX_SIM_SEGS`. A test can reach the segment
  cap without a million moves (about 350 MB of segments).
- The UI shows `play_precalc::TRUNCATED_NOTE` on its own line under the
  transport whenever `Script::truncated` is true. This covers an empty
  timeline, a zero-length timeline and a playable prefix with a positive
  length. The play bar's old `total <= 0` text "timeline truncated - ..."
  is gone. In that case the bar now shows nothing, and the note line says
  it. "nothing to run" stays for an empty timeline that is not truncated.

**Why.** The fix follows the research plan on the issue (comment
7448534993). A stop inside an op keeps its connector but drops later
moves. The shorter span failed the old `len + 1` test, so the connector
counted as a cut move: stock play cut a move that the timeline had
dropped, and a connector rapid showed a partial cut. The builder is the
one place that knows which segment is a connector. A list on `Script` is
a smaller change than a new `Seg` field, which has eight struct-literal
sites in three crates. `Script` literals use `..Default::default()`.
The decision file of #5679 said that stock play reads the truncation
flag. It did not. This change makes the transport read it.

**Considered and dropped.**

- Infer the connector from the first segment being a rapid. Ordinary
  path rapids are real moves (an intact op with a leading rapid is pinned).
- A full segment-to-move table on `Script`. It adds scope that the
  one-segment-per-move law does not need.
- A test that builds `MAX_SIM_SEGS` real segments: too slow and too large
  for the quick gate.
- Putting the note in the play bar's row. It would hide behind the
  scrub and the readout. Its own line keeps it visible next to the other
  stock lines (stop, hidden stock, precalc).

**Cost to change later.** Small. If a later builder emits more than one
non-move segment per op, `Progress::connector` becomes a count and
`index_at` subtracts it. `script_capped` can go if the cap becomes a
`Traverse` field.

Agent: m3-tbacon · mkinney
