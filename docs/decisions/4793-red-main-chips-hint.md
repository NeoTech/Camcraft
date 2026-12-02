## #4793 - Two test fixtures follow the straight-move law (c) of #4696

**What was decided.** The fix changes two tests, not the law. #4696 (PR
#4752) reads law (c) along each straight move. Two tests that #4752 did not
run then failed on `main`:

- `stock_source_holes::framed_stock_chamfer_live_refusal_keeps_hint_without_local_move_number`
  now uses the same 90-degree cone as `CM-0600-90`, with 25 mm of flute in
  place of 10 mm.
- `egui_app::tests::pane_fold::seed_warnings` now pins 93 warnings in
  place of 89.

**Why.** The chamfer test needs a chamfer that is clear before a part is
added. With the catalog tool it was not clear. A probe in the tilted frame
measured the tool on the stock surface. The Ø8 shank starts 10 mm over the
tip at Z9. It stood up to 6.8 mm inside the stock wall on moves 1 to 6 and
9. The old law read only the end of each move and did not see it. The new
law is correct, and the precondition of the test was a false pass. With 25
mm of flute the shank starts at Z34 along the axis. This is over the high
corner of the block (25.77).

The seed's Contour1 tool has a 15 mm flute on a 32 mm cut (`FluteShort`).
88 of its 93 warnings are `ShankHit`. The 4 new warnings are `ShankHit`s of
that buried shank in the middle of moves. The pin is a literal count, and
its purpose (a miscount in the chip counter fails) does not change.

**What was dropped.**

- A change to law (c) or to `reach_points`: the new reports are correct.
- A move of `MID` in the chamfer test: the plane at mid-wall is the
  subject of #2483.
- A count read from the toolpath in place of the literal: the literal is
  the guard against a miscount.

**Not changed.** Moves 7 and 8 of the old chamfer fixture were also
reported. The probe found no shank in stock there. This is the
conservative vertical column of a leaning band, which the law has used
since M5.1. It is not in the scope of this fix.
