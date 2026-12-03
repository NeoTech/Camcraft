## #4579 - Model groups: the document object (first PR)

**Decided.** A model group is a named entity that carries a
`ModelGroupDef { members }` component and nothing else, like a pattern
folder (#3012) carries a `PatternDef`. It is not a model: `model::is_model`
leaves it out, so the tree, `get_job`'s model list and "fit to models" do
not show it. Its members are model keys (`Name`), in group order. A model
is a member of one group at most. Groups do not nest (one level only;
#4580). Five undoable commands change groups: `CreateModelGroup`,
`RenameModelGroup`, `DeleteModelGroup`, `AddModelsToGroup` and
`RemoveModelsFromGroup`. Each has one MCP tool, and `list_model_groups`
reads them.

**Refusals, when the command is made.** An empty, too long (over 120
characters) or control-character name; a name that an entity has
(`NameConflict`) or a setup reserves; an unknown group; an entity that is
not a group; an unknown model; an entity that is not a model (a tool, a
stock, a group - so no nesting); a fixture; a model that is already in a
group; a model named twice; an empty add or remove list; a remove of a
model that is not a member. `TagFixture` refuses a model that is in a
group, so a group never holds workholding.

**A deleted model leaves its group (prune, not refuse).** `DeleteEntity`
takes the model out of its group in the same undo step, and its undo puts
it back at the same place. This is the #3012 `MemberDrop` law, so the
code path is a known one. Refusing the delete was the other option. It
was dropped: a person who deletes a part does not expect the delete to
fail because of a grouping, and a prune that undo restores is exact.
`DeleteEntity` on a group restores the group with its members too.

**A member that dangles anyway is not saved.** No other command removes a
plain model (the scout checked: `ImportModel`'s undo removes only a model
that it spawned, and history order undoes a later group change first).
For safety, the save leaves out a member that is no longer a model, with a
logged diagnostic. Thus no saved file breaks the load law below.

**Project file: no version rung.** A group is an entity row of kind
`group` with a `group: { members }` payload, the #3012 law. A document
without groups writes no such row, so its bytes do not change, and older
documents load unchanged. A reader from before #4579 meets the kind word
`group` and refuses the file by name; it never loads the file silently
without the groups. The load refuses a hand-edited file whose member is
not a model row of the file, or whose model is in two groups.

**Scope dropped to later PRs.** No UI, no group transforms, no per-group
settings or quantities (quantity needs #4578), no nested groups (#4580),
and no skill rows for the new MCP tools (a process file; a follow-up
issue).

**Cost to change later.** A version rung or a different payload shape is a
file-format change. Nesting changes the one-level law in
`model_group::member_problem` and the load law in `model_group_dto`.
