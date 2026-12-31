## #10176 - Two fixtures with known sizes that stand in each other hold the post

**What was decided:**

- **A new hold, `fixture_in_a_fixture`.** Two fixtures of one setup that share
  more than 0.02 mm (the contact limit `held_stock::TOL`) hold the post. The
  text names both and gives the depth: the shortest straight move along a side
  of one of the two after which no steel is in other steel. Fixtures that touch
  or are clear ask nothing. No stock is read, and no seat is offered: only the
  user knows which of the two stands wrong.
- **The sizes are read, not the mesh:** vises, plates, mod vise jaws and the nine
  accessories, as convex pieces, turned and tilted as they stand.
- **Where the drawing is wider than the steel, the smaller one counts.** A vise
  jaw is `jaw_width` wide (its mesh is drawn `width` wide), a round face is
  inside its circle, and a nest is open over the box round it.
- **What the sizes do not tell is not read:** a clamp or its stud in the bed of a
  vise or the body of a chuck (ledges and slots), and a stud in a plate or in a
  block (a 1-2-3 block is drawn with its holes solid).
- **The heel of a clamp is what the user puts there.** Each clamp is drawn with a
  heel, so a step block or a block that is drawn under the tail is the same steel
  two times. The heel is not read against the two. A step has the height that it
  has, so a tail is often higher than the toe, and the strap is drawn level: from
  the stud to its end it is not read against the two either. From the toe to the
  stud it is, and the stud is read against a step block.
- **A soft jaw can take the place of the hard plate.** The vise is drawn with its
  plates. A soft jaw that stands upright with its back to a jaw (a plain one, with
  no nest, either way round: it is the same steel), and in no more
  than the plate (`jaw_thickness`), is a warning: the post says it, and that it
  stands nearer to the cut if the plate is on. Deeper, or in the bed, it is held.
  **The maintainer can change this**: a hold there refuses a job that is right
  with the plate off, and no word at all lets a wrong drawing pass.
- **The text has the way out for each hold:** move one of the two until they only
  touch. The depth is that move.
- **Pairs that other rules ask stay with them:** a block or parallels in a vise
  (`bed`, `housing` of #10034, `in_a_jaw`), and a block, parallels
  or a step block in a mod vise jaw (#9966, #9984).
- **One fault is said one time, and no fault hides another one.** A block in a soft
  jaw of a vise has the word of that vise. The word of a vise on a block in its
  bed, its screw housing or a plain jaw is on another fault: where the block
  stands in a soft jaw too, that is said as well.
- **An imported shape has no known sizes** and is not read. That holds for a
  shape that was imported over a built-in fixture too.

**Why.** No machine has two fixtures in one place. The operator moves one of
them, and then the program and the fixture checks have read it where it does
not stand. On `main`, 87 of 91 pairs of kinds post with no word when they stand
5 mm in each other.

**Expectation changes of existing tests, recorded.** Three test jobs drew two
fixtures in each other by chance, and each is held now:

- `carried_vise_seat/uncut`: a block over a lower one in the same place. It
  stands beside it now.
- `carried_vise_seat/table`: a block "beside" a turned subplate stood 8 mm in
  it. The two are moved apart; the two rows keep their verdicts.
- `carried_vise_seat/own_jaws`: a vise that stands in the plate of a mod vise.
  The test asks for no hold on that plate; the hold is on the vise.

**What was considered and dropped.**

- The mesh test of `fixture_clash`: it has no depth, it reads the drawn width of
  a jaw as steel, and it needs 0.05 mm.
- A warning in place of each hold: the issue asks for a hold, and a block in a
  vise jaw is one already.
- To name the vise opening as the way out for a soft jaw. The fixed jaw of a
  standard vise does not move with it, and each jaw of a self-centering vise
  moves by half.
- The user's word ("seen on the machine"), as for a seat that is not known: here
  both sizes are known, so the way out is to correct a size or a place.

**With #9983.** Its head `1183ecb277` names two fixtures in each other too, but
only where the old sizes of an imported piece hold the setup. There one fault can
be named by both. It also reads imported and plain fixtures, by the box round
them, and this rule reads neither. So the pull request that merges second takes
out only the double: `in_each_other` of #9983 leaves the pairs where both sizes
are known to this rule and keeps the others, or this rule leaves out a pair that
has a hold. On a soft jaw that is drawn in the plate of its vise the two agree:
no hold.

**A limit.** The sizes do not tell a block that carries the tail of a clamp from
one that is drawn there by mistake. In the heel, or in the strap behind the stud,
it has no word, as on `main`.

**Cost to change later.** Small: one call in `seat_check_kept.rs` and two files. The readers
of the post gate moved from `seat_check.rs` to `seat_check_gate.rs` as they are,
for the size of that file.
