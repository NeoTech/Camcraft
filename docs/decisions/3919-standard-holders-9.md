## #3919 - Holder library: hydraulic expansion chucks on HSK-A63 (ninth slice)

Stacked on #5407 (branch `issue/3919-holders-8`): this slice adds rows
after the shrink-fit rows of that slice, in the same files.

**What was decided.**

1. **A new clamp kind, `Clamp::Hydraulic { bore, nose_d, body_d }`.**
   A hydraulic expansion chuck holds a plain shank of its bore, as a
   shrink-fit chuck does, but its body is not the DIN 69882-8 cone. The
   maker's catalogue gives the tool-side diameter D2 and the external
   diameter D, and no nose length. So the outline is **one straight
   body of D plus `HYDRAULIC_MARGIN` (2 mm, in radius) from the nose
   face**, then the same 45-degree flare to the flange that every
   holder has. The slim nose is narrower than that body, so the
   outline is never smaller than the steel. The cost is a wider
   outline near the nose than the real chuck has: a collision check
   may refuse a tight pocket that the real chuck clears. That is the
   safe side (Prime Directive). A user can draw an exact holder by hand.
2. **Ten entries on HSK-A63** (the library's only HSK-A63 hydraulic
   series), the maker's slim "short" series, bores 6 to 32 mm. Names:
   "HSK-A63 Hydraulic 6 mm" ... "HSK-A63 Hydraulic 32 mm". They sit in
   the library after the CAT30 entries and before the first shrink-fit
   entry, so the slice 8 tail (the last 38 entries) does not move.
3. **The picker** shows one grouped row, "HSK-A63 Hydraulic", the way
   Weldon and shrink-fit rows are grouped (bore for the tool's shank).
   `resolve("HSK-A63 Hydraulic", shank)` takes the bore of that shank
   and refuses a shank that no bore takes, by name.
4. **No existing entry or check changes.** The new variant is added to
   each `match` on `Clamp` (name, body radius, minimum gauge, shank
   fit, outline; the app component list, the MCP holder list, the
   picker text and the assembly-fit text). The existing arms are
   unchanged. A new test pins that the library had 463 entries before
   this slice and that all of them keep their place.
5. **Existing tests are widened, no check is weaker.** Reason: each
   one walks every library entry and matches on the clamp or the
   picker row, so the new variant needs an arm or a filter.
   `holder_library_hsk_tests.rs` counts the HSK ER and Weldon entries
   of each taper (`er_weldon()`, as slice 8 did for shrink-fit): the
   HSK-A63 hydraulic rows are not among them. The weldon picker test
   and `component_geometry_outline_tests.rs` get one more arm.
   `holder_library_tests.rs` (each outline validates, reads its nose
   radius): one new match arm for the hydraulic nose radius.
   `holder_library_shape_tests.rs` (each built-in holder reads back as
   an editor shape): hydraulic entries are skipped, because the shape
   editor has no hydraulic kind; their outline is pinned in
   `holder_library_hydraulic_tests.rs`. The editor itself is not
   changed.

### Recorded values (mm)

Article numbers are those of the maker's catalogue (Hoffmann Group,
GARANT "Slim hydraulic chuck Master Chuck, HSK-A 63 short", DIN 69893 /
ISO 12164-1 interface). Each row was read from the product page of that
article on 4 Dec 2026, at
`https://www.hoffmann-group.com/US/en/hus/p/307502-<D1>` (for example
`.../p/307502-12`; the pages for 6 and 8 mm are `307502-6` and `307502-8`).
D1 is the clamping diameter, D2 the
tool-side diameter, D the external diameter, A the gauge length.

| Article | Taper | D1 | D2 | D | A |
|---|---|---|---|---|---|
| 307502 6 | HSK-A63 | 6 | 21 | 27 | 80 |
| 307502 8 | HSK-A63 | 8 | 21 | 27 | 80 |
| 307502 10 | HSK-A63 | 10 | 24 | 32 | 85 |
| 307502 12 | HSK-A63 | 12 | 24 | 32 | 90 |
| 307502 14 | HSK-A63 | 14 | 27 | 34 | 90 |
| 307502 16 | HSK-A63 | 16 | 27 | 34 | 95 |
| 307502 18 | HSK-A63 | 18 | 33 | 42 | 95 |
| 307502 20 | HSK-A63 | 20 | 33 | 42 | 100 |
| 307502 25 | HSK-A63 | 25 | 44 | 52.5 | 115 |
| 307502 32 | HSK-A63 | 32 | 44 | 52.5 | 120 |

All ten rows are cited; the D values 27/32/34/42 equal the DIN 69882-8
body column that the library already holds for shrink chucks, and 52.5
is the maker's own value for 25 and 32 mm (the shrink table says 53).
The test `the_hsk_a63_hydraulic_rows_match_the_recorded_pages` holds
this table, typed from the page reads, not from the library's constant.

**Known uncertainty.** The same maker's regional pages disagree on D2
and D for one other article (a 12 mm chuck of another series: D2 18,
D 22.72 on one page, D 50 on another). The series above is read from
one regional page for each article and agrees with itself and with the
DIN 69882-8 pairs. Each entry is a start value: the user can set the
gauge length of the real holder.

**Why.** Issue #3919 names hydraulic chucks as open. A user with an
HSK-A63 spindle and a hydraulic chuck had to draw the holder by hand.

**Considered and dropped:**
- **Hydraulic chucks on BT40, SK40, HSK-A100.** The maker's BT40 pages
  list a single gauge length (A = 120) for the whole series or a
  different form (ADB); no matching short series was read for these.
  Left for a later slice.
- **Milling (power) chucks.** No public table with a body diameter for
  each bore was read in this slice.
- **A tapered nose for the hydraulic outline.** The nose length is not
  in the catalogue pages. A straight body is the conservative form.
- **Reusing `Clamp::Shrink` with a "Hydraulic" label.** It would
  advertise a DIN 69882-8 form that the chuck does not have, and the
  shape editor would read it as shrink-fit.

**Cost to change later.** Low. One table of rows and one margin
constant; a tool that references a library holder by name reads the new
numbers on the next load.
