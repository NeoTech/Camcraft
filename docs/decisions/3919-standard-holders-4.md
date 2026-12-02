## #3919 - Holder library: SK50 shrink-fit chucks (fourth slice)

**What was decided.**

1. **SK50 shrink-fit chucks** join `crates/tools/src/holder_library_shrink.rs`:
   one `BORES` row for SK50 (DIN ISO 7388-1, formerly DIN 69871, size
   50), after CAT50, with the bores 6, 8, 10, 12, 14, 16, 18, 20, 25 and
   32 mm. Each bore reads its nose (d2) and body (d3) from the existing
   DIN 69882-8 `SIZES` table of slice 2. No new size row is needed: the
   SK50 catalogue values are the same d2 / d3 as that table.
2. **The default gauge length** of each bore is the shortest length A
   of the published short series: 80 for 6-20 mm and 100 for 25 and 32
   mm. The user sets the real gauge length.
3. **The picker** shows one more grouped row, "SK50 Shrink", after
   "CAT50 Shrink" (the `BORES` order). `resolve("SK50 Shrink", shank)`
   gives the bore that takes the shank, or refuses by name.

The outline is drawn by the existing laws of slice 2: the nose and the
body `SHRINK_MARGIN` (2.0 mm in radius) wider than the table, the
4.5-degree nose cone, the 45-degree flare to the flange front, the SK50
flange (Ø97.5, 15.9 thick, 3.2 standoff) of slice 3. So the drawn
outline is never smaller than the table steel
(`the_outline_is_never_under_the_table_steel` covers each new entry at
its default and its shortest gauge length).

### SK50 shrink-fit, short series (mm)

| Bore d1 | Nose d2 | Body d3 | Length A (default gauge length) |
|---|---|---|---|
| 6 | 21 | 27 | 80 |
| 8 | 21 | 27 | 80 |
| 10 | 24 | 32 | 80 |
| 12 | 24 | 32 | 80 |
| 14 | 27 | 34 | 80 |
| 16 | 27 | 34 | 80 |
| 18 | 33 | 42 | 80 |
| 20 | 33 | 42 | 80 |
| 25 | 44 | 53 | 100 |
| 32 | 44 | 53 | 100 |

Sources (the standard's form as a tooling maker publishes it in its
public shop; the standard itself was not read):
- Haimer shop, "Shrink Fit Chuck Standard Version, DIN ISO 7388-1,
  SK50", the "short" A-length version, technical data of each order
  number 50.440.06, .08, .10, .12, .14, .16, .18, .20, .25 and .32 (D1,
  A, D2, D3). The maker describes the chuck as "similar to DIN
  69882-8". Each D2 / D3 is equal to the DIN 69882-8 row of slice 2
  (3919-standard-holders-2.md) for the same D1.
  https://shop.haimer.com/en/Shrink-Fit-Chuck-Standard-Version-DIN-ISO-7388-1-SK50/50.440.20
- The same shop lists longer versions of the same chucks (A 120 to
  200, for example 50.447.25: D1 25, A 120, D2 44, D3 53). They have the
  same d2 / d3, so a longer gauge length set by the user draws the same
  nose and body.

**Why.** Slice 3 left SK50 shrink-fit out because no SK50 table was
found (3919-standard-holders-3.md). The table above gives each bore and
its shortest length, so the library can draw them by its laws. Without
these entries a user with an SK50 shrink-fit chuck had to draw it by
hand, and the collision checks judged a hand-made shape.

**Considered and dropped:**
- **3, 4 and 5 mm bores on SK50.** The short series starts at 6 mm.
  Left out, the same as CAT40, CAT50 and BT50 in slice 2.
- **Inch bores on SK50.** No inch table for SK50 was read. Left out.
- **CAT30, NMTB, TG, Morse, hydraulic and milling chucks.** No new
  table was found for them in this slice; the reasons of
  3919-standard-holders-2.md and -3.md stay.
- **SF32** still waits for the owner's measurements (see the issue).

**Cost to change later.** Low. A bore is one pair in the SK50 `BORES`
row. A tool that references a library holder by name reads the new
numbers on the next load.
