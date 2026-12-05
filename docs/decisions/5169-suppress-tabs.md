## #5169 - Suppress single automatic tabs of a sheet profile

**What was decided.** The tabs of the Plasma, Laser and Waterjet profiles
get a list `suppress` of world X, Y points (operation record `JetTabsOp`,
generator record `SheetTabs`, project key `tabs.suppress`, absent when
empty). Each point removes the automatic tab whose gap middle stands
nearest it, within the tab width plus the kerf radius (the same reach as
a manual tab position). The other automatic tabs keep the places where
they were laid: the suppression is applied after the placement, and the
placement does not run again.

- The edit is the existing undoable `EditOperationParams`, from the tabs
  rows of the Passes tab and from the MCP tool `edit_operation`
  (`{"tabs": {"suppress": [[x, y]]}}`). No new command is necessary.
- The door refuses by name, when the edit is made: a point that is not
  finite, more than 256 points, and a suppression when no contour asks for
  automatic tabs.
- The generator refuses by name: a point that names no automatic tab
  within the reach (for example after the part geometry changed), and two
  points that name the same tab. A stale suppression never passes
  silently, and never removes a different tab than the one the user named
  far away.
- A manual tab cannot be suppressed: the user removes its position.
- The user can suppress each automatic tab of a contour. The contour is
  then cut whole, as with an override that turns its automatic tabs off.
  With a spacing, a suppression can leave a stretch longer than the
  spacing. This is the choice of the user, and the bridge law still checks
  each remaining tab.

**Why.** The reporter wants to drop one badly placed automatic tab without
the need to place each other tab by hand. The sheet tabs already state
manual tabs and contour overrides as world X, Y points, so a suppression
in the same form keeps one model, one file form and one MCP shape.

**Considered and dropped.**

- Suppression by tab number (for example "automatic tab 3 of contour C2").
  A number changes when the count, the spacing or the geometry changes,
  and it would then silently remove a different tab. A point refuses
  instead.
- A click in the viewport on an automatic tab, as the issue imagines.
  No viewport pick exists for the manual tabs either, the viewport does not
  draw the tabs, and the automatic positions are not returned to a caller.
  This is filed as #5319 (place and suppress tabs with a click).
- The "offset" parameter of the issue body. It is a separate feature
  (triage of worker-2), filed as #5318.
- The 2D Contour (milling) operation. It has only a tab count, a width and
  a height, and no manual positions. It is not the subject of the issue.

**Cost to change later.** Low. The key is additive and absent when empty,
so a file without it reads as before. A later pick (#5319) writes the same
list.
