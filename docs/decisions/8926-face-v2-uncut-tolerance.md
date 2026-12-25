## #8926 - V2 Face: the uncut-band check uses the row tolerance

**Decided.**

- `face_v2_stock::uncovered` accepts a band of up to 1e-6 mm between the
  sweeps of the flat, the tolerance of `check_rows` (`face_v2_rows`). Before,
  it accepted 1e-9 mm, tighter than the rows it proves: the lattice of the
  kernel moves a row by up to 5e-7 mm, so a stock such as 101.6 x 27.384375
  (flat end mill 6.35, step 3) was refused with "the band Y13.692 to Y13.692
  of the stock uncut", a band with no width. 32 of the 256 widths from 1 in
  to 5 in in 1/64 in steps were refused; now none.
- A band wider than 1e-6 mm is still refused by name. The row-end check
  ("stops short of the stock edge") keeps its 1e-9 mm: it is not the cause.
- Pinned by `face_v2_tests` (the issue's stock, the law over 1..5 in, a band
  of 2e-6 mm refused).

**Stamp.** No salt. A path that main plans is identical (probe against a build
of main); only jobs that main refused now plan, and a refusal leaves no stored
path to go stale. A V2 path cannot be posted.

**Not decided.** The V2 Circular work of #4888 may move this again.
