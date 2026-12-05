## #5546 - Text on the built-in accent reads 4.5:1

**Decided (by the UI owner, option 1):** the built-in themes use the
nearest accent fills that hold white text at the body tier: `#3276CF` dark
(4.54:1) and `#2576D6` light (4.52:1), from the 2026-11-29 UI/UX direction.
They replace SolidCraft's `#3A88EE` (2.93:1) and `#2678DA` (3.64:1). The
test now asserts `contrast::BODY`. The built-in tables publish a SolidCraft
palette with this accent (`built_in_palette`), so the Donate pill, the
selected tab, Generate and the kit pills all paint on one passing fill.

**Why:** 12-13 point labels are not large text; WCAG needs 4.5:1.

**Theme files:** a file that sets its own accent is not overridden. It
publishes `kit_palette` as before, and its text ink is `contrast::on_fill`
of its accent. A file without an accent takes the built-in one of its base.

**Dropped:** option 2 (keep 3:1 for bold labels and record an exception).
The semibold face stays for looks; it no longer carries the contrast.

**Accent states that carry a label (review fix):** the dark hover step
`mix(ACCENT_DARK, WHITE, 48)` is `#588FD8`, 3.32:1 under white. It is a
lift, kept for the follow law and the hover and selection strokes (lines,
3:1; a darker hover would sink those on the dark ground). In the built-in
tables it is never a label fill: hovered widgets fill with `field_hover`,
pressed ones with `field_active` (both tested at 4.5:1 with their ink),
and the kit pills and buttons publish `built_in_palette`, whose
`form_primary` is the accent itself. `kit_palette` (theme files) mapped
`form_primary = accent_hover`; it now takes the hover step only where the
label ink reads 4.5:1 on it, else the accent (`#3276CF` dark, `#2576D6`
light, 4.54:1 and 4.52:1). The readability gate now holds the label ink
on the accent and its hover to the body tier (`on_fill` always reaches
4.58:1, so no legal file is refused by it). **Dropped:** darkening the
dark hover (it breaks the lift law and the stroke contrast).
