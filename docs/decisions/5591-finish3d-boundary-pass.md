## #5591 - 3D Finish boundary pass (first slice: the pass and its feed)

Decided unattended by the issue worker `gh-2219838.tank-fresh` (account
`mkinney`), 2026-12-12.

**1. Where the pass runs: around the rectangle that the raster's cut samples span.**
The Parallel raster spans the shallow facets' bounds padded by a ball radius;
its lines start and end where the march finds ground. The pass walks the four
sides of the `(u, v)` rectangle that the raster's own samples span, each side
marched by the raster's laws (`march_curve`, the same ground, chord and step
budgets), so each pass sample is a centre that the raster itself could cut.
- Why: the padded frame's edge stands a ball radius off the part, where the
  march finds no ground (the first try emitted no pass at all on a block).
  The sample rectangle is where the first and last lines and the line ends
  actually run, which is where the half-diameter engagement is.
- Dropped: following the drive region's polygon. The raster has no region
  polygon (it uses facet bounds); a polygon walk is a new curve family with
  its own laws. That stays a follow-up if a non-rectangular region needs it.

**2. A 'Do not touch' item, the area controls and picked faces clip the pass like every other move.**
The pass is emitted before the area clip (`finish_clip::clip_path`), so the
clip cuts it where it would enter a keep-out, and the clip's own re-entry laws
and the guard run on it. Pinned: a tower on the raster's left edge leaves the
left side of the pass cut there and every move outside the clearance.
- Dropped: walking the protective offset contour around the keep-out. The pass
  stays on the legal side by the clip; a contour walk is a follow-up.

**3. The pass runs on the one-direction Parallel pattern only; other patterns and start/exit picks are refused by name.**
- Why: Parallel is the pattern of the maintainer's report. Crossed patterns
  (Multi, Scallop) and the other families have no single raster frame; the
  start/exit picks choose a raster corner that the pass would have to follow.
  Each combination is a refusal by name, never a silent skip.

**4. `boundary_rpm` is not in this PR.**
The toolpath (`cl::Toolpath`) and every post write one spindle speed for each
section (`Record::Param "SpindleSpeed"`); nothing can change S in the middle
of an operation. A mid-operation S change touches the CL model, the post
engine and each post's dialect (dwell for speed), under the safety floor.
- Recommended: a follow-up issue for the spindle record and the post law.
- This PR: `boundary_pass` and `boundary_feed` only. `Refs #5591`, the issue
  stays open for the rpm.

**5. The feed's machine-limit refusal stays at the post.**
A stated feed is checked at the command (finite and positive, `sane`). The
per-move feed check against the machine's axis limits already holds the post
(`machine/check.rs`), and it reads the boundary moves like every other move.
- Dropped: a second generate-time check; it would repeat the post's law.

**6. Two flat fields, no version step.**
`boundary_pass: bool` (absent = off) and `boundary_feed: Option<f64>` (absent
= the operation's feed), `#[serde(default)]` and skipped when default, so
every earlier file reads and writes unchanged. The digest writes a tag byte
`0x52` only when the pass is on, so every earlier op keeps its stamp, and an
inert saved feed with the pass off is no move change.

**Cost to change later:** low. The pass is one module
(`crates/motion/src/finishing3d/boundary_pass.rs`) behind one optional
argument of `raster_pass_seamed`; the fields are additive.
