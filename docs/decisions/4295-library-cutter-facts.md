## #4295 - Store cutter facts and insert running data in the component library

Keep `camcraft-components/1` and use the same optional `milling` and
`running` keys as the project file. Existing libraries read without a
migration, and the shared row checks apply to both formats.

Sync applies the core row and each optional value that the library
states. An omitted field leaves the document value in place, so syncing
a legacy entry cannot erase document cutter facts or running data.
Status compares the core row and only the optional fields that the
library states. A legacy link is up to date when the core row matches,
even if the document has its own facts. Sync records the library
entry's hash. Entries with neither optional field keep the original
hash input, so their saved links retain the same hash.

A format version increase would require another reader path for
existing files. Making the keys mandatory would require rewriting
every entry. A future change to the plain-entry hash would need a
compatibility check for existing links.
