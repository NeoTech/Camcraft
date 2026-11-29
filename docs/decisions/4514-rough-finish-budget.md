# #4514 - The 3d/rough-finish case fits the slow-runner budget

## Chosen

- Shrink the model of `3d/rough-finish` (option b): plate 50 x 50 to
  32 x 32 mm, dome base radius 18 to 10 mm and height 10 to 6 mm, grid
  40 to 32 cells per side. Stock 50 x 50 x 22 to 32 x 32 x 22, so the
  top stays at Z22 and the 2 mm roughing levels still end at Z8.
- Lower the parallel finish stepover from 1.5 to 2.0 mm. Keep every other
  operation parameter, the 60 s budget of `within()` in
  `crates/app/tests/example_catalog/support.rs`, and the posted dialect.
- Regenerate `model/rough-finish.obj`, `rough-finish.camproj` and
  `rough-finish.nc` with `cargo xtask catalog --case 3d/rough-finish`.
- Move the outer-stock witness of `pocket_re_entry_keeps_the_outer_stock_clear`
  to the flank of the new dome (Y -9.9) and pin the new surface Z 8.155466.

## Why

- The post-merge gate of commit 740b44133 was red on `basement-heater1`
  only: the two timed cases of `3d/rough-finish` exceeded 60 s. The
  diagnosis on #4514 records 37-40 s on normal hosts and over 60 s on that
  runner. No program assertion failed.
- The two 3D Finish operations dominate the debug time (10.2 s parallel
  and 13.8 s waterline before the change; 2.4 s and 6.0 s after). A smaller
  part and dome shorten both paths without changing what the case teaches:
  a 3D Pocket roughs the stock and two 3D Finish patterns remove its steps.
- Keeping the stock height and stepdown leaves the pocket level schedule
  unchanged. The three pocket tests that pin Z12 rapids, hop-plane plunges
  and the first solid plunge keep their constants.
- Local debug elapsed for the two timed cases fell from 35.4 s / 35.5 s to
  9.5 s / 9.7 s. At the 3x slowdown measured on `basement-heater1` that is
  about 30 s, leaving half the budget unused.

## Dropped

- Moving the case to the app heavy lane (option a): it needs a light twin
  and a gate-lane change, and it removes the case from the fast gate. The
  smaller model keeps the case in the light suite and fixes the failure on
  all runners.
- A dome with 12 mm base radius and 10 mm height: it was faster but the
  finish pass gouged the steep flank (0.05 mm), and `cam.verify()` refused
  to post. The 10 mm radius, 6 mm high dome verifies clean.
- Loosening the 60 s `within()` budget: it pins the light-lane contract and
  would hide a real regression in another case.

## Cost to change later

- Regenerate the three recorded files with `cargo xtask catalog --case
  3d/rough-finish` after any change to the case script, model or generator.
  A geometry change also moves the witness coordinates and surface Z in
  `case_3d_rough_finish.rs`. The catalog tests catch a stale recording.
