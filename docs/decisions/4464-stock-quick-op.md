## #4464 - Add a quick operation from Stock

Add an “Add quick op” form to the Stock page after DXF profiles. Use the existing atomic `AddQuickOp` command. Add per-shape fields and an “Apply recipe” action for stored recipes to profile rows. Keep the placement controls. Use the established MCP defaults for placement on the active stock and depth below its top. Use the existing “Place profile” action to set position.

This keeps profile creation and operation creation in one undo step. It also reuses the existing profile workflow and placement controls.

We considered a second standalone create command or UI path. We dropped it because the issue asks for adding and editing a quick op. A second create path would duplicate profile creation and expand scope.

Changing this later would require a separate visible workflow and tests.
