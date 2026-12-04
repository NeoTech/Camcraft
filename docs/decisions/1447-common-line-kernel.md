## #1447 - Common-line cutting: the kernel first, the nest option later

**What was decided**

1. This PR ships only the geometry kernel of common-line cutting,
   `camcraft_geometry::nesting::common_line`. It has `Refs #1447`, and the
   issue stays open.
   - `find_common_lines` finds the shared straight edges of placed part
     outlines and splits each outline into cut units.
   - `validate_common_cut` checks a cut order against the hold law.
   - `plan_common_cut` makes a simple order and checks it with the same law.
2. No caller uses the kernel yet. No toolpath and no posted G-code change.
3. The rule of the detection: facing edges of two parts that come closer
   than two kerf widths must be a common line (parallel, one kerf apart).
   If not, the layout is refused by name: `GapNotOneKerf` or
   `EdgesNotParallel`. Edges two kerf widths or more apart are separate cuts.
4. The tolerances: 0.001 mm on the gap (`GAP_TOLERANCE`), and a sine of
   1e-6 on the angle (`PARALLEL_SINE_TOLERANCE`).
5. The hold law: an uncut unit holds its part to the sheet, and an uncut
   shared unit holds its two parts to each other. A part must not be free of
   the sheet while one of its units is not cut. A cut order that breaks the
   law is refused with `FreedEarly`.
6. The planner is greedy: the parts from the lowest, then the leftmost; the
   first part of a group is one closed pass (one pierce); each later run
   starts in a kerf that is already cut.
7. "Marking first" needs no kernel work: `nesting::cut_order` already has
   `CutPhase::Marking` as the first sheet phase (#2159), and the post refuses
   a center punch after a cut (`posting_marks.rs`).

**Why**

- The issue wants an option on the nest, an MCP option and a golden `.nc` of
  two nested rectangles. `main` has no Nest entity (#2160 is open) and no
  sheet toolpath from a nest (#2161 is open). #2161 asks for "clean hooks for
  marking-first and common-line sequencing (#1447)". The kernel is that hook.
  The nesting kernel (#2158) and the sheet cut order (#2159) shipped in the
  same way, before their callers.
- Two parts and one shared edge make three path pieces: the shared edge and
  the remaining outline of each part. When two of the three are cut, one
  part is free. If the shared edge is the last of the three, the pair is free
  of the sheet as one block, and the last pass runs on loose material. The
  hold law refuses exactly that order. In each legal order, each part is
  free at its own last unit.
- The issue also says that no later pass may "start from" a free part. With
  a common line, the pass of the second part must start at the end of the
  shared kerf. Otherwise it needs a pierce, and common-line cutting saves
  none. The law reads the sentence as: a pass does not start on a unit of a
  free part. A start in a kerf next to a free part is permitted and counted
  (`CutReport::kerf_starts`), so that the caller can refuse it or pierce.
- The band of two kerf widths: below it, two separate kerfs leave a web
  narrower than one kerf, or they overlap. The option is for a nest that
  places parts at one kerf or at the usual part gap. A value between the two
  is a layout error, and a refusal shows it.
- 0.001 mm on the gap gives a size error of 0.0005 mm at most on each part.
  That is far below the accuracy of a plasma, laser or waterjet cut.

**Sources** (no Perplexity on this host; the dispatch permitted known
published literature)

- Manber, U. and Israni, S., "Pierce point minimization and optimal torch
  path determination in flame cutting", Journal of Manufacturing Systems
  3(1), 1984: shared edges as a graph, one continuous path through it.
- Dewil, R., Vansteenwegen, P. and Cattrysse, D., "A review of cutting path
  algorithms for laser cutters", International Journal of Advanced
  Manufacturing Technology 87, 2016: common cutting, pierce count and the
  precedence rule (an inner contour and a held part before the cut that
  frees it).
- No camlib code and no HSMWorks material was read.

**Considered and dropped**

- The full issue in one PR: not possible without #2160 and #2161.
- A common-line option directly on `PlasmaProfile` (two parts in one
  operation): the plasma emitter cuts one part with its holes, and the
  option belongs to the nest by the issue text. It would also change posted
  G-code before the sheet verification of #2161 exists.
- An optimal path (Chinese postman on the unit graph, as in Manber and
  Israni): more code and no safety gain. The greedy plan passes the same
  law. An optimiser can replace the planner later; the law stays.
- A refusal of each start in a kerf next to a free part: it removes the
  pierce that the issue wants to save.
- Arcs: the issue names straight edges only. Facing arc chords one kerf
  apart are refused by name.

**Cost of a change later**

Low. The module has no caller. The types are plain data, and the law is one
function. #2161 decides how a pass becomes a kerf-compensated path with
leads, and can change the planner without a change to the law.

**What remains on #1447** (after #2160 and #2161)

- The option on the nest (off by default), with the kerf from the tool.
- The passes as plasma, laser and waterjet toolpaths, with the pierce and
  the lead off each part outline.
- The marking flag on jet operations and its order across the sheet.
- The golden `.nc` for the plasma post, the path check of the part size and
  the MCP option.
