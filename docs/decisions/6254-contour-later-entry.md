## #6254 - 2D Contour: a later piece or a later ring that dives into uncut stock names its stand-in

**Decided.** Where the contour's ring-to-ring link (`contour_link::ring_link`)
ends in an axial plunge into stock that the level has not cut
(`plunge_law::into_solid`, over the stock footprint, the tool centre-cutting),
and the asked entry of that engagement is not Plunge, the plunge is a named
stand-in dive: one `entry:` note per site ("... axial dive into uncut stock
instead at (x, y) ...", a new tail of `entry_warn::STAND_IN_TAILS` that
`is_stand_in_dive` reads) and the marker `STAND_IN_DIVE_NOTE`, so
`entry_warnings` posts one `StandInDive` warning that counts them (#5730).
This covers both paths of the issue: a later clipped piece of an avoid
contour, and a ring after a keep-down link that failed its proof. On both
paths the asked entry is `p.entry` on the first level and the level arm
`p.links.arm(p.entry)` below it, as `ring_entry` reads it: a level
transition applies only from one level down to the next, so a Plunge
transition does not make a first-level piece's plunge the asked entry. The avoid
contour's failed wall arc now writes the same `entry:` note as the plain
contour (`contour.rs`).

**Why.** The issue's "Done means" allows the asked entry, a named stand-in,
or a refusal. A centre-cutting tool may legally plunge, so the motion is
kept and named (Prime Directive: no silent plunge into solid); a tool that is
not centre-cutting is already refused there by the plunge law's guard, and
then no stand-in note is written. The change is small, local to the link,
and reuses the #5730 warning, so the app sees it with no new warning kind.

**Dropped.** Engaging the asked helix or ramp at each later piece and ring
(`engage_level`): it needs the entry room of each piece (the centre and the
certified region of the avoid contour are per ring, not per piece) and an
Arc on the wall side that a keep-down link today skips; a larger change with
new geometry, left for a follow-up if the maintainer wants the asked entry
there. A refusal was dropped: the plunge is legal for a centre-cutting tool.

**Cost to change later.** Low: the stand-in is one call in `ring_link`; a
real entry there would replace the call and the note would disappear with
the plunge.
