## #4674 - Viewport pick for the Face and the hole kinds

The one viewport pick of `start_exit_pick.rs` now serves the Face (#3998)
and Drill, Bore and Thread (#3960), as well as the contour and the slots.
`pick_tab` names the tab of each kind: Geometry for the Face, Drill and
Thread, Lead in / Lead out for Bore. The Pick buttons sit in the group
body, so they show before a point is stated.

A Face pick writes the clicked point. The generator already snaps it to the
nearest corner of the region, so the UI does not repeat that rule. A hole
pick writes the centre of the hole under the click. A click counts as on
a hole inside its radius plus 0.5 mm, because an edge pick rides the rim.
A click on no hole writes nothing and says so in the status line.

Dropped: a snap search to the nearest hole at any distance. It would move a
pick to a hole that the user did not click, and the motion rule
(`hole_order`) refuses a point that is on no hole. No generator code
changed, so the motion is the same as for a typed point.
