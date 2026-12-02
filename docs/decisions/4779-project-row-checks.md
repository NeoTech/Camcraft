## #4779 - project file: refuse corrupt rows on open, one same-file rule

**Decided.** A new pass `project::row_checks::check` runs over all entity
rows after `validate_kind` and before any world write. It refuses a row
with a non-finite placement or a zero-norm rotation, and it refuses two
rows with one name, across all kinds. `DiskStamp::changed` now uses
`read_only::same_file`, so the overwrite guard and the read-only guard
agree on "the same file".

**Why.** The WCS row already had the placement rule (#327); the other kinds
fell through to `model::set_transform`, which used the identity with only
a log line. A by-name lookup keeps one of two rows with one name, so the
post could read the wrong row. One rule for "the same file" closes the
relative-open, absolute-save hole.

**Dropped.**
- A load note instead of a refusal for the bad rotation: the Prime
  Directive prefers a clean refusal of a corrupt file, and no command can
  write such a row.
- Adding the checks to `validate.rs`: it is at the 400-line limit, and a
  name check needs all rows, not one.
- Uniqueness per kind only: the world's by-name lookups do not filter by
  kind, so a tool and a model with one name also collide.

**Cost to change later.** Low: one function, one call site.
