## #5143 - Move the drawing model before unit resolution

Both readers return the same drawing model. The DXF module re-exports the
original type names so callers can keep their imports and struct literals.
`LayeredEntity::entity()` gives new callers a format-neutral accessor. The public
`primitive` field keeps its spelling for existing literals and field access.

A field rename would require caller edits in the same pull request. Keep that
migration in #5144 and the later caller issues. Add unit resolution and tolerance
presets in the second pull request so reviewers can check the type move on its
own.
