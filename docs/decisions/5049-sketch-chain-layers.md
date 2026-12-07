## #5049 - sketch chain layers in the UI

- Chosen: the actions sit on each profile row of the Stock page ("DXF profiles"). Chains are ticked with checkboxes (first 100 listed), the target layer is a text field, two buttons queue `MoveChainsToLayer` and `SplitSketch`.
- Why: the Stock page already holds the profile rows and their error text (`ErrorScope::Setup`); no new page, so the layout anchors stay.
- Dropped: picking chains in the viewport (larger work, a follow-up if wanted).
