## #10285 - An arc has a largest radius

**Decided.** A step back along a straight is no arc, and each arc has a largest
radius. There are two limits, and both come from the words of a program.

- **The arc fit: 10 m** (`ARC_FIT_R_MAX`). A program states the centre with three
  decimals, and a control works with about seven digits: 9999.999. A run on a
  larger circle keeps its own points. The biarc fit had this limit already.
- **Every arc: 100 m** (`cl::ARC_RADIUS_MAX`). An eight-digit word ends at
  99999.999. The path builder gives an arc over it as chords with a bow of at most
  5 nm (`cl::ARC_CEILING_BOW`), one for each 2 mm or more. That is half of the
  strictest law on a path, the kerf law of the wire (10 nm).

**Why.** A rest pass went 0.01 mm past a point and came back. The fit read the
farthest vertex as the top of a bow, but it stood on the line of the chord, past
its end. Three points on a line name no circle, and the rounding of the last
digit gave one with a radius of 1e13 to 1e15 mm. At that size the checks of the
fit can not see the step back. Verify had no finding, and the program posted.

**The parts.**

1. The fit: a run whose farthest vertex is on the line of its chord and past an
   end is not one arc. A circle over 10 m is not a fit yet, so a longer run can
   still be one.
2. The path builder: an arc over 100 m that a generator or an importer gives it is
   chords. Some arcs do not go through it: the programmed moves of a compensated
   span. Those come from the same fit, or from a drawn arc of a wire job.
3. The guard by name, for each arc that is left (a stored path, a saved stream, a
   compensated span of a drawn arc). Verify and the post door of the app name the
   operation and the move, on each kind of machine and with no machine. The post
   engine gives no script the arc, and the standalone post writes no file, also
   with `--allow-swallowed`.
4. A project: a stored path with such an arc, in the walk or in a compensated span,
   reads Stale, with a note.

**Why the guard is in the engine and not in each post script.** The engine is the
one place that all scripts read their moves from, also a script of a user. The
same place refuses an arc with an unknown start (#4680).

**What changes in the output.** Each fitted arc with a radius over 10 m posts as
straight moves through the points it was fitted to. The path is not farther from
its points than before, and it has more blocks. The limit reads the radius of
each fit, and a short window on a wall with rounded points gives a rough radius.
So a wall of 8 to 10 m can end in more pieces, and a wall of 10 to 12 m can keep
single arcs between its straight moves. All are within the tolerance. A smaller
arc, with no step back, is as before.

**Stamps.** No stamp salt. A salt makes every stored operation Stale for a defect
that few have. A stored path with an arc over 100 m reads Stale, and all others
keep their stamp. A stored path with an arc between 10 m and 100 m posts as before
until it is generated again.

**Dropped.**

- One limit for all. 10 m for every arc refuses an arc that a drawing states, and
  100 m in the fit gives centre words of eight digits where straight moves are
  just as near.
- A limit from the bow (an arc with a bow under a program step is a line). Arcs of
  1 to 3 m over a short step are in right jobs, and they would change.
- Chords with a bow of one micrometre. The wire job of a drawn side of 200 m was
  refused, because the chords came 0.0006 mm nearer to the product.
- A larger tolerance for the step back in the sweep check. The radius is still
  wrong, and the angle of a step at 1e14 mm is only rounding.

**Limits.** The long way round a circle over 100 m stays an arc and is refused:
nothing can say what it was meant to be. So does an arc that needs more than 4096
chords (8 m of an arc of 100 m). The V2 planner has its own fit (`pathkernel`),
with no largest radius: it can still give arcs of 10 to 100 m. The post refuses
each V2 path today. The native Agie post does not use the engine; it takes only
radii of 0.5 to 20 mm. No program was run on a controller.

**Cost to change.** Each limit is one constant.
