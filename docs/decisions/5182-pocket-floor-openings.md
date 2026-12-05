## #5182 - An opening through a pocket floor is not an island

**What was decided.** A pocket-family operation on a picked floor (face,
rim chain or wall patch) cuts the area its rings enclose minus the part
material standing above each ladder plane, also when nothing stands
there (`operation/area.rs`, `pocket_region_on_part`). Before, that last
case fell back to reading the rings by parity, so every inner ring of the
floor became an island, even a hole through it. The fallback is kept only
where it gives the same area as the enclosed rings (no ring inside
another), so every pick without an inner ring stays byte-stable.

`detect_pockets` (`recognize`) counts as `islands` only the inner rings
with material standing above the floor (the #2440 boss test), and lists
the others as `holes`.

**Why.** A ring with nothing above the floor inside it is open air: a
through hole, or a recess below the floor. Planning the pocket around it
refused a counterbore over a through hole as "narrower than the tool",
and left full-depth ribs across a slot with holes in its floor, with no
message. The rule was also inconsistent: with a real boss in the same
floor, the islands were already read from the part, and the hole was cut
over.

**Dropped.**
- Reading the face's Hole loops as the island list on the generate path:
  the region law already reads islands from the part at every plane.
- The paths that do not read the part (a pick on the stock, heights that
  do not resolve, containment On or Outside) keep the parity reading, as
  before: the first two have no part to read, and containment On or
  Outside does not take the island law.
- A face's knotted (Open) inner loop, a hole tangent to the outer ring,
  is still skipped on the generate path. Islands are read from the part,
  so a boss there is still cut around and a hole is cut over; it is not
  changed here.

**Cost to change later.** Small: one line in `pocket_region_on_part`, and
the count split in `recognize`.
