## #9899 - Raise `plastics_pom` chip load limit to match `acrylic` on the router curve

**Decision.** Add `WorkMaterial::Plastics` (`plastics_pom`) to `WorkMaterial::router()` and set its `fz10` windows in `crates/tools/src/cutting.rs` to the same values as `WorkMaterial::Acrylic`: carbide `(0.14, 0.22)` mm/tooth and HSS `(0.10, 0.15)` mm/tooth. Cutting speeds (`vc`) and Kienzle constants (`kc11`, `mc`) stay unchanged.

**Why.** When #3068 introduced the router materials (`acrylic`, `hdpe`) on `router_scale`, `plastics_pom` remained on the metal curve (`fz_scale`) with a much lower `fz10` (`0.06..0.15` carbide). At 3.175 mm (1/8 in) carbide, the ceiling was `0.0397` mm/tooth, so standard starting cuts (e.g. `0.127` mm/tooth at S12000 F1524, 1 flute) exceeded 3× and were refused. With the router curve and acrylic `fz10`, the 3.175 mm carbide ceiling is `0.0705` mm/tooth (`1.80×` for `0.127` mm/tooth: warned, not refused, while cuts over `2×` are still refused).

**What also changes.**
- `chip_pair.rs`, `commands/tool_hold.rs`, and `cutting.rs` all read `WorkMaterial::window` / `chip_scale`, so the check, held-tool edit, and suggestion share the same ceiling.
- Suggested feeds in `plastics_pom` rise accordingly (using the midpoint of the new `fz10` range).
- Above ~28 mm diameter, the router curve yields a slightly lower scale than `fz_scale`.
- V-bits in `plastics_pom` now read at half diameter like other router materials (#3068).

**Dropped.**
- Moving only the curve (`0.0481` mm/tooth) or only `fz10` (`0.0582` mm/tooth): both still refuse `0.127` mm/tooth.
- Raising the refusal factor above `2×`: outside #9899 (requires maintainer decision in #9898).
- Using the higher `hdpe` range: `acrylic` is the more conservative starting value.
