## #3919 - Holder library: shrink-fit chucks on HSK-A100, HSK-A50, HSK-A80 and HSK-A40 (eighth slice)

**What was decided.**

1. **Shrink-fit chucks** (DIN 69882-8 form) join the built-in holder
   library on four HSK tapers that slices 6 and 7 added: HSK-A100,
   HSK-A50, HSK-A80 and HSK-A40. They are four more rows of `BORES` in
   `crates/tools/src/holder_library_shrink.rs`, after SK50, in the
   library's HSK order (A100, A50, A80, A40).
2. **The nose (d2) and body (d3) of each bore** are the DIN 69882-8 values
   that the library already has (`SIZES`, slice 2). The maker's pages for
   these four tapers give the same d2 and d3 for each bore from 6 to
   32 mm (see the table). The outline law does not change: the nose and
   the body are drawn `SHRINK_MARGIN` (2 mm) wider in radius.
3. **The bores and the default gauge lengths** are the maker's short
   series ("short", length A) for each taper:

   | Taper | Bores (mm) : length A (mm) |
   |---|---|
   | HSK-A100 | 6:85, 8:85, 10:90, 12:95, 14:95, 16:100, 18:100, 20:105, 25:115, 32:120 |
   | HSK-A80 | 6:85, 8:85, 10:90, 12:95, 14:95, 16:100, 18:100, 20:105, 25:115, 32:120 |
   | HSK-A50 | 3:60, 4:60, 5:60, 6:80, 8:80, 10:85, 12:90, 14:90, 16:95 |
   | HSK-A40 | 3:60, 4:60, 5:60, 6:80, 8:80, 10:80, 12:90, 14:90, 16:90 |

   Each length is longer than the shortest body that the outline law
   can draw (collar f1 + 1 mm). A pin asserts `min_gauge() <= gauge_len`
   for each new entry.
4. **The picker** shows four more grouped rows, "HSK-A100 Shrink",
   "HSK-A50 Shrink", "HSK-A80 Shrink" and "HSK-A40 Shrink", after
   "SK50 Shrink". No row before them moves.
5. **No change to the spindle mounts.** The four tapers are already
   spindle mounts (slices 6 and 7).

### Recorded values (mm)

Each row is read from the maker's product page of that article. D1 is
the clamping diameter, A the length from the gauge line to the nose
face, D2 the nose diameter, D3 the body diameter.

| Article | Taper | D1 | A | D2 | D3 |
|---|---|---|---|---|---|
| A10.140.06 | HSK-A100 | 6 | 85 | 21 | 27 |
| A10.140.14 | HSK-A100 | 14 | 95 | 27 | 34 |
| A10.140.20 | HSK-A100 | 20 | 105 | 33 | 42 |
| A10.140.32 | HSK-A100 | 32 | 120 | 44 | 53 |
| A80.140.06 | HSK-A80 | 6 | 85 | 21 | 27 |
| A80.140.32 | HSK-A80 | 32 | 120 | 44 | 53 |
| A50.140.10 | HSK-A50 | 10 | 85 | 24 | 32 |
| A50.140.16 | HSK-A50 | 16 | 95 | 27 | 34 |
| A40.140.10 | HSK-A40 | 10 | 80 | 24 | 32 |
| A40.140.16 | HSK-A40 | 16 | 90 | 27 | 34 |

All 38 entries, one row each. Each row is the "short" version row of
the maker's variant list for that taper (article, bore, taper, length
A), read on 3 Dec 2026. Each article page is at
`https://shop.haimer.com/en/Shrink-Fit-Chuck-Standard-Version-DIN-69893-1-<taper>/<article>`
(for example `.../DIN-69893-1-HSK-A100/A10.140.14`), and each page lists
the whole short series of its taper. The A10 articles also have a
"with Cool Flash" twin with the suffix `.26` (same bore and length A);
the plain article is cited here.

| Article | Taper | D1 | A (default gauge) |
|---|---|---|---|
| A10.140.06 | HSK-A100 | 6 | 85 |
| A10.140.08 | HSK-A100 | 8 | 85 |
| A10.140.10 | HSK-A100 | 10 | 90 |
| A10.140.12 | HSK-A100 | 12 | 95 |
| A10.140.14 | HSK-A100 | 14 | 95 |
| A10.140.16 | HSK-A100 | 16 | 100 |
| A10.140.18 | HSK-A100 | 18 | 100 |
| A10.140.20 | HSK-A100 | 20 | 105 |
| A10.140.25 | HSK-A100 | 25 | 115 |
| A10.140.32 | HSK-A100 | 32 | 120 |
| A50.140.03 | HSK-A50 | 3 | 60 |
| A50.140.04 | HSK-A50 | 4 | 60 |
| A50.140.05 | HSK-A50 | 5 | 60 |
| A50.140.06 | HSK-A50 | 6 | 80 |
| A50.140.08 | HSK-A50 | 8 | 80 |
| A50.140.10 | HSK-A50 | 10 | 85 |
| A50.140.12 | HSK-A50 | 12 | 90 |
| A50.140.14 | HSK-A50 | 14 | 90 |
| A50.140.16 | HSK-A50 | 16 | 95 |
| A80.140.06 | HSK-A80 | 6 | 85 |
| A80.140.08 | HSK-A80 | 8 | 85 |
| A80.140.10 | HSK-A80 | 10 | 90 |
| A80.140.12 | HSK-A80 | 12 | 95 |
| A80.140.14 | HSK-A80 | 14 | 95 |
| A80.140.16 | HSK-A80 | 16 | 100 |
| A80.140.18 | HSK-A80 | 18 | 100 |
| A80.140.20 | HSK-A80 | 20 | 105 |
| A80.140.25 | HSK-A80 | 25 | 115 |
| A80.140.32 | HSK-A80 | 32 | 120 |
| A40.140.03 | HSK-A40 | 3 | 60 |
| A40.140.04 | HSK-A40 | 4 | 60 |
| A40.140.05 | HSK-A40 | 5 | 60 |
| A40.140.06 | HSK-A40 | 6 | 80 |
| A40.140.08 | HSK-A40 | 8 | 80 |
| A40.140.10 | HSK-A40 | 10 | 80 |
| A40.140.12 | HSK-A40 | 12 | 90 |
| A40.140.14 | HSK-A40 | 14 | 90 |
| A40.140.16 | HSK-A40 | 16 | 90 |

**The 3, 4 and 5 mm chucks on HSK-A50 and HSK-A40** are a slim form on
the maker's pages: D2 10, no D3, body diameter A1 16.29 (A40, 3 mm), 16.2
(A40, 4 and 5 mm) and 15.02 (A50, 3 and 5 mm). The library draws these
bores with the DIN `SIZES` rows (d2 11 / 14 / 16, d3 15 / 22 / 22) plus
the 2 mm margin: a nose of Ø15 or more and a body of Ø19 or more. That
is wider than the slim chuck at each point. The outline is never smaller
than the steel. The same rows are already used on HSK-A63, HSK-E40 and
HSK-E32.

Source (a tooling maker's catalogue pages; the DIN 69882-8 standard
itself was not read): Haimer shop, "Shrink Fit Chuck Standard Version,
DIN 69893-1", one page for each taper, with the article rows above:
- https://shop.haimer.com/en/Shrink-Fit-Chuck-Standard-Version-DIN-69893-1-HSK-A100/A10.140.14
- https://shop.haimer.com/en/Shrink-Fit-Chuck-Standard-Version-DIN-69893-1-HSK-A80/A80.140.06
- https://shop.haimer.com/en/Shrink-Fit-Chuck-Standard-Version-DIN-69893-1-HSK-A50/A50.140.06
- https://shop.haimer.com/en/Shrink-Fit-Chuck-Standard-Version-DIN-69893-1-HSK-A40/A40.140.06

**Why.** Issue #3919 group 4 asks for shrink-fit holders on the tapers
of groups 1-3. The library had shrink-fit chucks on HSK-A63, F63, E40
and E32, but not on the HSK sizes of slices 6 and 7. A user with an
HSK-A100 or HSK-A50 spindle had to draw each shrink-fit holder by hand.

**Considered and dropped:**
- **HSK-A125, HSK-E25 and CAT30.** The maker's shop has no standard
  shrink-fit page at the same path for these tapers (HSK-A125 has only
  other product lines). No recorded series, so left out.
- **The 18, 20 and 25 mm bores on HSK-A50 and HSK-A40.** The maker's short
  series stops at 16 mm on these tapers. Not added.
- **Longer series** (ZG120, ZG130, 160 mm). The default gauge length is a
  start value: the user sets the gauge length of the real holder. The
  short length is used, as on the other tapers.

**Cost to change later.** Low. Each taper is one row of `BORES`. A tool
that references a library holder by name reads the new numbers on the
next load.
