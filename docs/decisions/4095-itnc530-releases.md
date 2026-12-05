## #4095 - Klartext post: every iTNC 530 release from NC 340422 (step 3a)

**What was decided.** The Klartext post no longer checks for NC software
`340490-03` only. It accepts each iTNC 530 release that the HEIDENHAIN
dialect resolver knows, and the resolver flags decide the words:

- Cycle 200 on the `q395` level (60642x-04, profile `itnc-60642x-04`)
  writes `Q395=+0` after `Q211` (depth to the tool tip, the same meaning
  as the `q211` level, which has no Q395; iTNC 530 cycle manual for
  60642x-04; HEIDENHAIN Cycle Programming 670388-24, printed p74). Each other level is refused by name.
- Cycle 32 follows `g62Mode` and `g62TMaxUm`: `itnc-340422`, `itnc-49x`
  and `itnc-60642x-04` need option 2 in the machine file for
  `32.2 HSC-MODE`. Without it, a finish ask writes T only and a rough ask
  is refused by name. T above 10 mm is refused on 340422 and
  34049x-01..-04.
  Source: for 340422 the User's Manual 375 738-24 lists the finish/rough
  and rotary-axis parameters of cycle 32 under software option 2
  (printed p6), heads cycle 32 "software option 2" (printed p451) and
  shows `CYCL DEF 32.0 TOLERANCE`, `32.1 T` and `32.2 HSC-MODE TA` in its
  example (printed p453). The 34049x-01 manual 533 190-20 has the same
  heading (printed p449), and `itnc-49x` already reads it as
  `option2`. Thus the resolver flag `g62Mode` of `itnc-340422` changes
  from `yes` (inherited from 340420) to `option2`. For `itnc-49x` and
  `itnc-60642x-04`: 533 190-22 section 8.10, p509-511.
- Refused by name: NC 340420 (cycle 247 sets a datum value there, so
  `dialectCheck` refuses it), each release that the dialect table does not
  know, and each model other than iTNC 530 (TNC 640 is step 3b).

This supersedes item 5 of `5258-manual-change-verified.md` (the fixed
340490-03 check stays): the differences that it named are now resolver
flags that the post reads.

**Why.** The words of this post (TOOL CALL by number, M140 MB MAX, M137,
cycles 200/206/207/9/32/247, 4 decimals) are the same on all iTNC 530
releases from 340422, except the items above. The flags already carry
these items, so a fixed release check only refuses correct programs.

**Dropped.** Refuse 60642x-04 until a machine owner confirms it: dropped,
because the manual states the Q395 list and `Q395=+0` keeps the depth
meaning. HSC-MODE on 340422 without option 2 (the old `yes` flag):
dropped, because no page of 375 738-24 shows it and the post would
write an unconfirmed word. Refuse every cycle 32 on 340422 without
option 2: dropped, because p6 puts only the finish/rough and
rotary-axis parameters in option 2, the same evidence on which
`itnc-49x` posts T only. A per-release golden for each release: dropped;
one sweep test pins byte-identical output for 340422-01, 34049x-01..-08
and 60642x-01..-03 against the Picomax (34049x-03). `itnc_340422_smoothing.nc`
is the 340422 smoothing with option 2 (the same bytes as the Picomax
with option 2), and `itnc_60642x_04_cycles.nc` pins the Q395 words.

**Cost to change later.** Low: a new flag value adds one branch in the
post and one golden. The missing-identity refusal text still names
"iTNC 530 NC 340490-03" as an example, to keep the 12 refusal goldens.

**DIN/ISO post.** `assets/posts/heidenhain.cps` reads the same `g62Mode`
flag. On 340422 without option 2 it now writes `G62 T..` (no P01/P02) and
a rough request gives the option-2 note; with option 2 it writes the P01
form. Before this PR it wrote `G62 T.. P01 0|1 P02 0` on 340422 in both
cases. The new output is the careful one. The test
`itnc_340422_g62_mode_needs_option_2_as_34049x` (ISO post) pins both cases.
