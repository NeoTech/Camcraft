## #10260 - The fixtures are judged on the way down that the post sends

**Decided.** The laws of the fixtures read the first rapid of a path from the clearance height down to its end, as the laws of the stock do since #10187. They read it in two ways: with the lean of its end held, and with the head in its turn from upright to that lean. Each finding is on move 0 and holds the post. The generator, the post gate and the report of the fixtures read the same.

**Why.** A Multi-Axis Contour opens with a rapid of no length at its Retract height. The laws got that path and judged the end of the rapid alone. A clamp over the tip of a leaning tool was hit at rapid with no finding.

**Choices.**

1. **The motion is corrected, not the laws**, with the function of #10187 (`verify::posted_start`). No stored path and no posted block changes.
2. **The turn of the head is read too** (`verify::turning_start`). The post writes `Z42. A-45.` in one block, so the tool is upright at the top of the way. A clamp to Y2.7 beside the tip at Y5 is clear of the tool with its lean held, and the turning tool hits it. *Dropped:* the held lean alone. The program of that clamp then still posts. *Dropped:* the turn alone. A post can write the rotary words before the way down.
3. **The live read is in `fixture_struck`**, so a clamp that is tagged after generation holds the post, and the refusal names it. The heights are read from the document (`operation::posted_opening`). A clearance height that cannot be read is a refusal by name.
4. **On a chain of rotaries that turns the work, both the held descent and the turning descent from home (`A0 C0`) to the first solved pose are tracked and judged against all workholding, including fixed steel.** The held descent tracks `posted_opening`'s `held` path along the chain (`chain_turning`), and the turning descent tracks `turning_start` (`stand` at home to `way` at `Retract`) chord-subdivided (`track_subdivided`) against fixed steel too. Never drop fixed steel on the turn.
5. **No stale stamp.** A fixture never makes a path stale, and the post gate reads the fixtures again each time.

**Known limits.**

- The turn starts from upright. A program whose tool before this one ends with the head at a lean starts the turn there: not read.
- A turn at the clearance height itself, before the way down, is not read.
- A second part of the setup in the way of a Multi-Axis Contour gives no finding, on the way down and also where the tool stands in it. This operation has no law for the other parts (`depth_law_of`, `is_part_kept_kind`). It is a different fault, with its own issue: #10361.
- Copies of a pattern folder need nothing here: a path with a leaning tool is refused there.

**Cost to change later.** Low: two functions in `camcraft-sim`, one small module, one place in `fixture_struck.rs` and one in `generate.rs`.
