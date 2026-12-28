## #8151 - Issues says where a finding is, what no table checked, and when to check again

**Decision.**

- A finding of a Drill, Bore or Thread names the holes of each contact by their
  numbers in the list ("holes 3 and 4"). Where a complete scan of the part has
  a modeled thread in each of them, it says so and gives the way out. Another
  operation gives the place of the move that Show move shows. No finding and
  no hold changes.
- An operation with a path, in a stated material, on a tool that a cutting-data
  table speaks for but that does not state its material (or a mill its
  flutes), has a Review row: "the speed of DR-1000 was not checked for Mild
  steel: the tool states no material". The button opens the row that states
  it. The post goes on. No material is assumed for a shipped tool. A tool with
  its own values for that material gets no row.
- A path keeps a display-only fingerprint of the workholding that it was judged
  against. When the workholding changes after the cut (a clamp is tagged or
  moves), the operation reads "Check again": the cut stays current, and the
  post still judges the workholding. The fingerprint is an optional key of the
  project file (`fixture_stamp`); an older build ignores it, and a file without
  it reads as before. The Checks card is not changed.

**Why.** The words told the user that something was wrong without saying
where, and a moved clamp read as up to date.

**Dropped.** The origin of a number under its word in the file (it changes the
file format of the numbers; the feeds page has its own). The live fixture walk
in the Checks card, and the reason of a fixture check that could not finish
(main returns no reason there).

**Cost to change later.** Low for the words. The fingerprint is one key in the
path record.
