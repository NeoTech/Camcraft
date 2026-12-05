## #5546 - Text on the accent fill reads 4.5:1 on the built-in themes

**Chosen:** the built-in themes paint text-bearing accent surfaces with a
darker fill, `Tokens::accent_fill()`: #295FA6 on dark (the accent is
#3A88EE) and #1E5FAC on light (the accent is #2678DA). The test
`text_on_the_accent_reads_at_the_tier_of_its_face` now asserts
`contrast::BODY` (4.5:1) for the built-ins, as it already did for a theme
file. A theme file keeps its own accent as the fill, with
`contrast::on_fill` as the ink. There is no exception to the 4.5:1 floor.

The fill is used where text sits on the accent:

- the open operation tab (`op_tabs::tab_bar`), white label;
- the Donate pill of the app bar, whose label the kit paints in its
  `app_bar_text` (#E6EAF2), not in the pill's `ink`;
- the machines pane's "New blank" button while it is enabled, now with an
  `on_accent` label (it was the egui text ink, 2.72:1 dark and 3.28:1
  light). Disabled, it stays the plain button.

| Fill | white | #E6EAF2 | #E6EAF2, pill hovered |
|---|---|---|---|
| #3A88EE (dark accent) | 3.54 | 2.93 | 2.68 |
| #2678DA (light accent) | 4.39 | 3.64 | 3.27 |
| #295FA6 (dark fill) | 6.40 | 5.31 | 4.55 |
| #1E5FAC (light fill) | 6.39 | 5.30 | 4.56 |

**Why these fills:** the issue's 2.93:1 and 3.64:1 are the Donate pill's
label (#E6EAF2) on the accent; the 3.54:1 and 4.39:1 that the WCAG formula
gives for white are the op tab's. Both pairs are right. The UI/UX fills of
2026-11-29 (#3276CF, #2576D6) were computed against white, and with the
pill's #E6EAF2 they read only 3.76:1 and 3.75:1. The kit also lightens a
hovered pill 8 % toward its label (`lerp_to_gamma(app_bar_text,
0.08 * lift)`, lift 0 to 1). The chosen fills are the accent darkened
toward black by the least step that keeps #E6EAF2 at 4.55:1 or more on the
fully hovered pill.

**Considered and dropped:**

- `contrast::on_fill` for the built-ins: it gives black labels, against
  the white-on-accent look of decision 659, and it cannot reach the pill,
  whose label ink the kit sets.
- Changing `Tokens::accent`: that moves the follow-law derivation of
  theme files, the selection stroke, the accent rule under the tabs and
  every mark in the accent, and parts it from the accent of the kit
  controls.
- Keeping 3:1 as a recorded exception: the labels are 12.5 to 13 point,
  and passing fills exist.

**What stays as it was, and why it passes or is out of scope:**

- A pressed ribbon cell: its ink is `on_fill` of the accent, black at
  5.94:1 dark and 4.78:1 light.
- The kit primary button (Generate, the bar tray's Done): light is white
  on #236EAD at 5.38:1. On dark its fill is the accent and the kit itself
  switches to the better ink, black at 5.94:1. So the two primaries nearly
  match on light only. On dark, Generate is black on #3A88EE while Donate
  is #E6EAF2 on #295FA6.
- Marks, not text (WCAG 1.4.11, 3:1): the kit check-box tick, the tray
  badge tick, the activity bar, the check square, the tree dot.
- The accent as a text colour on the panel ground (op page tones,
  machine file validation, the assistant): not text on the accent fill.
- Under a theme file the Donate pill's label stays kit-owned
  (`app_bar_text` on the file's accent) and is not guaranteed 4.5:1. That
  needs a change in the SolidCraft kit (a follow-up issue there).
- Kit controls that CamCraft does not draw (filter badge, segmented
  primary, stages, history group, menu badge, sphere badge, preference
  cards) are outside this repository.

**Cost to change later:** the two fills are consts in
`crates/ui-kit/src/theme/skin/accent_fill.rs`; the pins measure what is
painted, so a new fill only has to pass them.
