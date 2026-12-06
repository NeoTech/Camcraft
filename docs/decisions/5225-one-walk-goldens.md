## #5225 - Take the one-walk output into two stale pins of #5014

**Decided.** Main went red at 4007bc86c (#5014, the one letter walk of
#5013). The test at f4b40213a is green. Both red tests pin output that
#5014 changed on purpose, so this PR updates the pins and does not change
the code:

1. `examples/first-continuous-4axis-part.nc` is regenerated with
   `WRITE_GOLDEN=1` (the `.camproj` stays byte-identical). 131 of 2866
   lines change.
2. `microarc_test_part::document_post::wrapped_document_post_matches_the_setup_post`
   no longer expects the default (Fanuc) post to refuse the microARC wrap.
   It now expects an A-only TCP program with no B word.

**Why (readings).**
- 4-axis golden: the example's moves carry axes stored with 6 decimals,
  for example `[0.0, -0.702205, 0.711975]`, whose length is not 1. The old
  post read `asin(-y)` of that raw vector: 44.60418025608636 degrees.
  `cl::pose::letters` reads the unit vector, which is the true direction:
  44.60417283497046 degrees. The difference is less than 1e-5 degrees.
  The wrap turns in steps of 1.640625 degrees, so many A words sit on a
  rounding tie of the third decimal. 129 lines flip one tie by 0.001
  degrees (for example `A54.141` becomes `A54.14`). The G93 `F` words of
  the next blocks change with the A words. At NC lines 1148-1149, two X
  feeds at a held A75.469 now post `G93 ... A75.468 F127.646` and then
  `A75.469 F1016.104`. At 8 in/min these are the inverse times of the
  0.0625 in and 0.0077 in moves (128 and 1039 without the 0.001-degree
  turn). No word moves by more than the word resolution. The XYZ words
  do not change. The same letters feed the replay and the verdict laws.
- microARC: the wrap passes A +/-90. The old canonical reading gave B180
  there, and the B word was the only reason for the old refusal
  ("tilted move commands B - the machine states no B rotary"). The walk
  now picks the equal branch `(180 - A, B 0)`, so no block commands B.
  The Fanuc program has `G43.4` TCP and part-frame XYZ. Example: the
  PathPilot block `X0.0073 Y0 Z0.3395 A7.477` posts on Fanuc as
  `X0.0073 Y-0.0442 Z0.3366 A7.477`. -0.3395 sin 7.477 = -0.0442 and
  0.3395 cos 7.477 = 0.3366. The verification report is clean.

**Dropped.**
- Read the raw axis again in the walk, as the old post did. A trial
  restored the raw reading only for an axis that is unit to 1e-9. It did
  not change the output, because the stored axes are 1e-8 or more off
  unit. A raw reading for all axes reads a biased `asin` and goes back
  on #5013's one-walk law. That is the decision of the #5013 author, not
  of a red-main fix.
- Relax `wrapped_nc::compare` for the F words. The rule accepts only an
  inverse-time F that comes from the turn alone. A wider rule would hide
  real feed changes.

**Open.** The default Fanuc post now writes `G43.4` for a Tormach microARC
on PathPilot. Whether the machine check must refuse TCP output on a
control without TCP is a separate question. This PR does not answer it.

**Cost to change later.** If the walk reads the axes in a different way,
run the same `WRITE_GOLDEN=1` step and change the test again.
