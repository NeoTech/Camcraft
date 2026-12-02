## #1867 - Pocket, Adaptive2D and Offset2D on DXF sketch chains

**What was decided.** The closed chains and layers that a user picks on a DXF profile become the region of a 2D Pocket, Adaptive2D or Offset2D. One resolver, `operation/area_sketch.rs`, builds this region. The resolver puts the region into the same slot that face picks use.

Nesting is measured by shared area. A chain inside another picked chain of the same profile is an island. Chains of different profiles get no depth. They join by union. A picked loop of one profile around an island of another profile clears that island. This is by design: a profile's islands come only from its own picked chains.

Partly overlapping chains are refused by name. Open chains are refused by name. A pocket on DXF chains takes no tilt.

These refusals come at the pick. The area door (`area_gate`, through `selection_refusal`) reads the same resolver when an operation is created, edited or given picks. Generate refuses again as a backstop. A whole profile as the source can be created, and Generate refuses it with a pick hint.

The region is built by depth. Outer areas are added. Islands are removed. Areas inside an island are added back.

A sketch source gives no permission to cut a kept part. The selection has no part facets, so the keep check judges every part of the setup at generation. The stock simulation gives a sketch pocket no credit. The post re-judges a part added after generation. Tests in `contour_dxf_sketch/sketch_area_kept.rs` pin this.

**Why.** Nest sheets and drawings carry blind pockets as closed contours. Vertex tests misjudge an island that touches its wall. The #1864 review showed that parity across profiles turns a loop into a hole. The #5012 review asked that partly overlapping chains are refused. It also asked that a drawn chain gives no permission to cut a kept part.

**Considered and dropped.**

- A whole profile as the pocket source. A sheet holds many parts.
- Automatic islands. Only picked chains count as islands.
- A tolerance field on the pocket kinds. The 2D Contour default of 0.01 mm is used.
- New default heights for a sketch source.

**Cost to change later.** Low. The resolver is one file. Automatic islands would add the unpicked children of a picked chain.
