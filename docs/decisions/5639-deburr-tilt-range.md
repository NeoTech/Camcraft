## #5639 - The Multi-Axis Deburr names its tilt cap and lean by field and range

**What was decided.** `OpParams::named_refusal` gains a Multi-Axis
Deburr arm (`multiaxis_deburr_op::lean_refusal`). `max_tilt_deg`,
`lead_deg` and `lag_deg` outside `0..=85` degrees
(`multiaxis::MAX_TILT_CAP_DEG`) are refused as
`<field> must be from 0 to 85 degrees (got <v>)`; a lean
`|lead_deg - lag_deg|` above `max_tilt_deg` is refused with the three
values. `list_operation_types` gives these three fields a
`"range": { "min": 0, "max": 85, "unit": "deg" }` from a new small module
`mcp/kind_ranges.rs`, which reads the same constant.

**Why.** The issue's "Done means": the refusal names the field and its
range, and the listing states the range. The numbers come from the one
constant that `is_sane` and the motion kernel use, so the text, the
listing and the door cannot drift apart. `is_sane` keeps its rule as the
backstop.

**Considered and dropped.**
- "More than 0" (the issue's example wording): the door has always taken
  0 inclusive (a zero tilt cap is a valid upright ride), so the text says
  "from 0 to 85". Changing what values are accepted is out of scope.
- A general range table for all kinds' fields in `list_operation_types`:
  bigger than this bug; `kind_ranges.rs` is the place where other bounded
  fields can be added one kind at a time.
- Adding the fields to `field_refusal.rs`: that file reads shared
  "positive" and "0 or more" rules for all kinds; the Deburr rule is
  kind-specific and has a relation between fields, so it belongs with the
  kind's other named refusals.

**Cost to change later.** Low: one function and one table entry. The
`range` key is additive in the MCP listing.
