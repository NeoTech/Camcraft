## #2221 - Play an external NC program in the document's 3D view

**Recommended default, taken unattended** (AGENTS.md "Autonomous Work
Law").

- **Keep the program read-only.** Each document owns its playback. The
  operator maps T numbers to document tools, catalog tools or entries in a
  `.camtools` library for this run. Stop or a project edit ends the run.
  Importing operations would change the job and suggest that CamCraft
  could post the file again. Playback adds no project command or MCP tool.
- **Use the NC runner of #2218.** The window shares the control presets
  of `simulate_gcode`. The operator confirms the initial tool point in
  work coordinates, in mm. When a move needs the work origin or a G28
  or G30 reference in machine coordinates, the operator supplies it.
  Assuming zero could put the approach on the wrong side of the stock.
  The two lathe dialects belong to #2226.
- **Keep the desktop responsive.** Checking a long program against stock
  can take seconds. Stage the document once, check the copy on a worker,
  and match its document, revision, setup and saved contents before showing
  the result. Cancel discards the answer and lets the calculation finish.
  A tab holds at most one check. The browser and documents that cannot be
  copied use the window. The latter report the reason in Issues.
- **Use one playback worker and one view.** The stock worker cuts the
  prepared moves. The timeline keeps the source line of each move so that
  Issues can take the operator to the block and the view can highlight
  the current segment, even when one block makes several moves. A second
  viewer would need its own mapping and stock display. Without a target
  model, playback shows stock removal and leaves deviation unjudged.
  Playback hides the project solids while the stock is visible, so
  an uncut blank or the target cannot cover a gouge. The Models switch
  shows them again without changing the document's visibility settings.
  Fixtures remain visible according to their existing settings.
- **Keep the control point and cutting point separate.** For turning,
  the program drives the touched-off point. A fitted body follows the
  nose centre in the stock plan. We take the translation from the
  prepared moves, in the same work frame, so the body and the stock
  see the same offset even on a reversed axis. The conversion is the
  inverse of CamCraft's `crates/post/src/post/nose_tip.rs` (#630).
  Without a fitted body, a circle shows the nominal nose radius for
  a turning insert. It says nothing about holder clearance.
- **Keep the cutting edge visible.** A turning program opens with the
  accumulated paths hidden. Paths in the listing and the viewport
  command control the same overlay. The active move and the cutting
  outline stay visible when the overlay is off. A fitted turning body
  uses its insert zone to distinguish the insert from the holder.
  A two-flute drill or a four-flute square end mill shows flutes only
  when the tool declares their count and a usable helix angle.
  The grooves are illustrative, inside the
  cutting envelope, with a fixed phase. A missing or incompatible
  profile keeps the revolved cutter. Both document and NC views leave
  the shank, holder, stock removal and clearance checks unchanged.
- **Use the declared edge for boring.** A round nose swept along two
  parallel passes leaves a gap whenever their spacing exceeds its
  diameter. A Q3 tool can also declare the straight tangent length
  and angle. Its rounded segment is the convex hull of two equal
  nose discs. The end centres are separated by the tangent length
  toward smaller radius and positive spindle Z. This keeps the
  programmed shoulder and limits the cut even across an air gap.
  The field, contact probes and displayed outline share that shape.
  The bar, holder mesh and insert exclusion box define no cutting
  length. Without an entry we retain the nose and say so in setup.
  The same optional binding in `simulate_gcode` accepts
  `{"3":{"name":"Bar","edge_length_mm":3,"edge_angle_deg":15}}`
  as the `tool_map` value. A plain tool name keeps its previous meaning.
- **Display only the travelled part of a turn.** The CPU worker cuts a
  prefix of the nose-centre move on a copy, with the same profile and
  spindle as the whole pass. This also works when a layer cannot draw
  the operation. Rotary slices still require their preceding pose.

- **Keep playback inspection outside the document.** A horizontal spindle
  view for mixed work keeps Z along the spindle while showing the
  generated turning approach from above. Lathe input retains its own
  radial axis. A single inspection panel shows either a slice of the
  CPU stock field or a projection of the timed moves. A slice through the
  axis preserves differences on opposite sides of the stock, such as an
  offset pocket. Revolving one side would hide those differences.
- **Use one clock for the map, stock and program.** Project the original
  program points, including the legs between operations. Draw curves
  with short chords, but seek to the original move times. In a dwell,
  keep the cursor still. Wait for pending stock work before seeking.
  Bound work per plot by the number of moves and line segments. State
  when the window omits moves. The 3D path filter and map visibility
  are independent so a user can see the insert without a stack of lines.

Cost to change later is small for a new control preset. Saving assignments
in a project would require tool references, undo, file support and an MCP
command.
