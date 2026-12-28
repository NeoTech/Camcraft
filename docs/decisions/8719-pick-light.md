## #8719 - Light only what a click takes

**Decision.** The light under the mouse and the click go through one routine
(`pointer_pick::visit`). Each pick has one check. The light asks it, and the
click asks the same check before it changes something. A thing that the click
refuses stays dark. A click on it still says why. In Models mode the light is
the box round the whole model, because the click takes the whole model.

A drag moves the view and a click picks, also while the Orbit, Pan or Zoom tool
is on. Look at takes its click on the release, as each other pick. Escape ends
an armed pick of the setup page or a Look at first, then the view tool, then it
does what the open page says.

**Why.** Main lit each face, edge and corner under the mouse, also those that
the click then refused. With a view tool on, main took no click at all.

**Dropped.** A list of the things that each pick accepts, kept beside the
receivers: two lists drift apart. The wall that lights its whole outline is in
#9532.

**Cost of changing later.** Low. A new pick adds its check and its receiver in
one row of `pick_accept::receiver`. No project data changes.
