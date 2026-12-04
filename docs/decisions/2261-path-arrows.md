## #2261 - Filled direction arrows in a second colour, spaced along the feed travel

**What was decided.**

- The line chevrons on the feed moves are replaced by filled arrow heads.
  An arrow is one instance of the existing 32-byte overlay segment layout:
  the anchor on the path and a point behind it on the same move. A new
  `vs_arrow` / `fs_arrow` stage (`crates/ui/src/viewport/arrow.rs`) builds
  one triangle on the screen, centred on the anchor. Its size is in pixels
  (seven line widths, held to 10-32 px), so the arrow stays small at each
  zoom level. The anchor takes the overlay's lift toward the eye.
- One arrow per 40 chevron arms of straight feed travel, never closer than
  60 mm (six times the old 10 mm pitch). The distance carries from move
  to move, so a run of short moves does not collect marks. A path with
  feed travel but too short for one arrow gets one arrow at the middle of
  its longest feed. Arcs take no arrows, as before.
- The arrow colour is a new `Semantic::arrow` entry in each of the six
  colour-vision sets (`theme/verdict.rs`): teal `[0.10, 0.78, 0.82]` on the
  dark ground (house and protan/deutan), white for tritan; deep teal
  `[0.00, 0.42, 0.47]` on the light ground, near-black for tritan. The
  pairs `arrow/feed` and `arrow/gouge` are added to `must_distinguish`, so
  the CIEDE2000 gate holds them for each eye.
- The arrows are built with the path lines and kept in the same
  `PathLineCache` entry, and they ride the same work turn. They travel in
  their own list (`PathOverlay::arrows`, `Scene::arrows`,
  `View3D::set_arrows`) and draw after the overlay lines.
- Review of `edcce038c` (the decisions of the rework):
  - One path is one shared list: its lines, then its arrows, then its
    warning marks (`path_overlay::Built`). The frame shares ranges of it
    (`Overlay::share_range`) and copies nothing until the upload. The
    work turn keeps one entry for each path, so 64 visible paths fit the
    64-entry turn cache.
  - Each arrow records the line count that draws its feed
    (`PathDraw::arrow_at`). When the budget cuts a path's lines, its
    arrows stop at the last drawn feed and its marks do not draw. The
    frame's arrow ceiling logs the arrows that it drops.
  - The warning crosses of warned moves leave the line list for their own
    list (`PathOverlay::marks`, `Scene::marks`, `View3D::set_marks`). The
    viewport draws them last, with the wide line pipeline, so an arrow
    never covers a cross. They still count in the path vertex budget.
    The refusal mark and ghost stay in the line list.

**Why.** The maintainer asked for "a small solid painted arrow in teal
color" and "about 1/3 of arrows instead or even fewer". The chevrons had
the feed colour and the line style of the path, so the marks read as path.

**Considered and dropped.**

- World-space arrow triangles through the solid `VERTEX_LAYOUT` pipelines:
  their size follows the zoom, against the issue's "small at each zoom
  level", and they need a separate depth and lift story.
- Marking arrow instances inside the overlay line buffer (a flag in the
  colour alpha): one draw call, but a hidden flag in a colour channel that
  each line producer could set by accident.
- A `Tokens` entry for the arrow colour: the token table is in the
  SolidCraft kit branches' theme files (#4245). The move colours already
  live in `Semantic`, under the colour-vision gate, so the arrow joins them.
- Teal for tritan: tritan vision sees teal against the green feed at about
  6 CIEDE2000, under the 20 floor. White (dark ground) and near-black
  (light ground) pass at 27 or more.
- Spacing by screen distance: needs a rebuild on each camera change, against
  the frame cost rule (#2238). The path distance is cached once.
- Drawing the arrows before the overlay lines (so the crosses draw over
  them): the path line then draws a stripe through each arrow head.
- A depth bias that puts the arrows behind the crosses: it puts them
  behind their own path line too, with the same stripe.

**Cost to change later.** The spacing, the size and the colours are
constants (`path_arrows.rs`, `viewport/arrow.rs`, `theme/verdict.rs`). A
theme-file key for the arrow colour would move one field into the token
table and its gate.
